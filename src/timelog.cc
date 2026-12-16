#include <system.hh>

#include "timelog.h"
#include "xact.h"
#include "post.h"
#include "account.h"
#include "journal.h"
#include "context.h"

namespace abacus {

namespace {
void create_timelog_xact(const time_xact_t& in_event, const time_xact_t& out_event,
                         parse_context_t& context) {
  unique_ptr<xact_t> curr(new xact_t);
  curr->_date = in_event.checkin.date();
  curr->code = out_event.desc; // if it wasn't used above
  curr->payee = in_event.desc;
  curr->pos = in_event.position;

  if (!in_event.note.empty())
    curr->append_note(in_event.note.c_str(), *context.scope);

  long secs = long((out_event.checkin - in_event.checkin).total_seconds());
  if (context.journal->time_round > 0 && secs > 0) {
    int r = context.journal->time_round;
    secs = ((secs + r - 1) / r) * r;
  }

  char buf[32];
  std::snprintf(buf, 32, "%lds", secs);
  amount_t amt;
  (void)amt.parse(buf);
  VERIFY(amt.valid());

  auto post = std::make_unique<post_t>(in_event.account, amt, POST_IS_TIMELOG);
  post->set_state(out_event.completed ? item_t::CLEARED : item_t::UNCLEARED);
  post->pos = in_event.position;
  post->checkin = in_event.checkin;
  post->checkout = out_event.checkin;

  // Set xact temporarily so register_account can access the payee when
  // applying payees_for_unknown_accounts mappings from account directives.
  post->xact = curr.get();
  account_t* account = context.journal->register_account(in_event.account->fullname(), post.get(),
                                                         context.journal->master);
  post->account = account;

  post_t* raw_post = post.release();
  curr->add_post(raw_post);
  account->add_post(raw_post);

  if (context.journal->bucket) {
    auto bp = std::make_unique<post_t>(context.journal->bucket, amt.negated(),
                                       POST_IS_TIMELOG | ITEM_INFERRED);
    bp->set_state(out_event.completed ? item_t::CLEARED : item_t::UNCLEARED);
    post_t* raw_bp = bp.release();
    curr->add_post(raw_bp);
    context.journal->bucket->add_post(raw_bp);
  }

  if (!context.journal->add_xact(curr.get()))
    throw parse_error(_("Failed to record 'out' timelog transaction"));
  else
    curr.release(); // NOLINT(bugprone-unused-return-value)
}

std::size_t clock_out_from_timelog(std::list<time_xact_t>& time_xacts, time_xact_t out_event,
                                   parse_context_t& context) {
  time_xact_t event;

  if (time_xacts.size() == 1) {
    event = time_xacts.back();
    time_xacts.clear();
  } else if (time_xacts.empty()) {
    throw parse_error(_("Timelog check-out event without a check-in"));
  } else if (!out_event.account) {
    throw parse_error(_("When multiple check-ins are active, checking out requires an account"));
  } else {
    bool found = false;

    for (std::list<time_xact_t>::iterator i = time_xacts.begin(); i != time_xacts.end(); i++)
      if (out_event.account == (*i).account) {
        event = *i;
        found = true;
        time_xacts.erase(i);
        break;
      }

    if (!found)
      throw parse_error(_("Timelog check-out event does not match any current check-ins"));
  }

  if (event.checkin.is_not_a_date_time())
    throw parse_error(_("Timelog check-in has no corresponding check-out"));
  if (out_event.checkin.is_not_a_date_time())
    throw parse_error(_("Timelog check-out has no corresponding check-in"));

  if (out_event.checkin < event.checkin)
    throw parse_error(_("Timelog check-out date less than corresponding check-in"));

  if (!out_event.desc.empty() && event.desc.empty()) {
    event.desc = out_event.desc;
    out_event.desc = empty_string;
  }

  if (!out_event.note.empty() && event.note.empty())
    event.note = out_event.note;

  if (!context.journal->day_break) {
    create_timelog_xact(event, out_event, context);
    return 1;
  } else {
    time_xact_t begin(event);
    std::size_t xact_count = 0;

    while (begin.checkin < out_event.checkin) {
      DEBUG("timelog", "begin.checkin: " << begin.checkin);
      datetime_t days_end(begin.checkin.date(), time_duration_t(23, 59, 59));
      days_end += seconds(1);
      DEBUG("timelog", "days_end: " << days_end);

      if (out_event.checkin <= days_end) {
        create_timelog_xact(begin, out_event, context);
        ++xact_count;
        break;
      } else {
        time_xact_t end(out_event);
        end.checkin = days_end;
        DEBUG("timelog", "end.checkin: " << end.checkin);
        create_timelog_xact(begin, end, context);
        ++xact_count;

        begin.checkin = end.checkin;
      }
    }
    return xact_count;
  }
}
} // unnamed namespace

void time_log_t::close() {
  if (!time_xacts.empty()) {
    datetime_t now = CURRENT_TIME();

    // Drop any open check-ins whose check-in time is still in the future
    // relative to the effective "now".  No time has elapsed yet for such
    // entries, so there is nothing to record -- and auto-closing them at
    // "now" would produce a check-out before the check-in (an earlier report).
    for (auto it = time_xacts.begin(); it != time_xacts.end();) {
      if (now < it->checkin)
        it = time_xacts.erase(it);
      else
        ++it;
    }

    std::list<account_t*> accounts;
    for (time_xact_t& time_xact : time_xacts)
      accounts.push_back(time_xact.account);

    for (account_t* account : accounts) {
      DEBUG("timelog", "Clocking out from account " << account->fullname());
      context.count +=
          clock_out_from_timelog(time_xacts, time_xact_t(none, now, false, account), context);
    }
    assert(time_xacts.empty());
  }
}

void time_log_t::clock_in(const time_xact_t& event) {
  if (!time_xacts.empty()) {
    for (time_xact_t& time_xact : time_xacts) {
      if (event.account == time_xact.account)
        throw parse_error(_("Cannot double check-in to the same account"));
    }
  }

  time_xacts.push_back(event);
}

std::size_t time_log_t::clock_out(const time_xact_t& event) {
  if (time_xacts.empty())
    throw std::logic_error(_("Timelog check-out event without a check-in"));

  return clock_out_from_timelog(time_xacts, event, context);
}

} // namespace abacus
