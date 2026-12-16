#include <system.hh>

#include "stats.h"

#include "post.h"
#include "report.h"
#include "xact.h"

namespace abacus {

void report_statistics::operator()(post_t& post) {
  statistics.update(post, /* gather_all= */ true);
}

void report_statistics::flush() {
  std::ostream& out(report.output_stream);

  if (!is_valid(statistics.earliest_post) && !is_valid(statistics.latest_post))
    return;

  assert(is_valid(statistics.earliest_post));
  assert(is_valid(statistics.latest_post));

  // Use inclusive day count: a single-day period spans 1 day, not 0.
  // This also prevents division by zero when computing the per-day rate
  // for journals whose transactions all fall on the same date.
  long period_days = (statistics.latest_post - statistics.earliest_post).days() + 1;

  out << format(_f("Time period: %1% to %2% (%3% days)") % format_date(statistics.earliest_post) %
                format_date(statistics.latest_post) % period_days)
      << '\n'
      << '\n';

  out << _("  Files these postings came from:") << '\n';

  for (const path& pathname : statistics.filenames)
    if (!pathname.empty())
      out << "    " << pathname.string() << '\n';
  out << '\n';

  out << _("  Unique payees:          ");
  out.width(6);
  out << statistics.payees_referenced.size() << '\n';

  out << _("  Unique accounts:        ");
  out.width(6);
  out << statistics.accounts_referenced.size() << '\n';

  out << '\n';

  out << _("  Number of postings:     ");
  out.width(6);
  out << statistics.posts_count;

  out << " (";
  out.precision(2);
  out << (double(statistics.posts_count) / double(period_days)) << _(" per day)") << '\n';

  out << _("  Uncleared postings:     ");
  out.width(6);
  out << (statistics.posts_count - statistics.posts_cleared_count) << '\n';

  out << '\n';

  // Use latest_past_post (most recent non-future posting) so that
  // future-dated transactions don't yield negative "days since" values.
  // Fall back to latest_post only if every posting is in the future.
  out << _("  Days since last post:   ");
  out.width(6);
  out << (CURRENT_DATE() - (is_valid(statistics.latest_past_post) ? statistics.latest_past_post
                                                                  : statistics.latest_post))
             .days()
      << '\n';

  out << _("  Posts in last 7 days:   ");
  out.width(6);
  out << statistics.posts_last_7_count << '\n';
  out << _("  Posts in last 30 days:  ");
  out.width(6);
  out << statistics.posts_last_30_count << '\n';
  out << _("  Posts seen this month:  ");
  out.width(6);
  out << statistics.posts_this_month_count << '\n';

  out.flush();
}

} // namespace abacus
