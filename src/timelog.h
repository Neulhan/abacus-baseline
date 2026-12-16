/**
 * @addtogroup data
 */

/**
 * @file   timelog.h
 *
 * @ingroup data
 */
#pragma once

#include "utils.h"
#include "times.h"
#include "item.h"

namespace abacus {

class account_t;
class journal_t;
class parse_context_t;

class time_xact_t {
public:
  datetime_t checkin;
  bool completed;
  account_t* account;
  string desc;
  string note;
  position_t position;

  time_xact_t() : account(nullptr) { TRACE_CTOR(time_xact_t, ""); }
  time_xact_t(const optional<position_t>& _position, const datetime_t& _checkin,
              const bool _completed = false, account_t* _account = nullptr,
              const string& _desc = "", const string& _note = "")
      : checkin(_checkin), completed(_completed), account(_account), desc(_desc), note(_note),
        position(_position ? *_position : position_t()) {
    TRACE_CTOR(time_xact_t, "position_t, datetime_t, bool, account_t *, string, string");
  }
  time_xact_t(const time_xact_t& xact)
      : checkin(xact.checkin), completed(xact.completed), account(xact.account), desc(xact.desc),
        note(xact.note), position(xact.position) {
    TRACE_CTOR(time_xact_t, "copy");
  }
  time_xact_t& operator=(const time_xact_t&) = default;
  ~time_xact_t() noexcept { TRACE_DTOR(time_xact_t); }
};

class time_log_t : public boost::noncopyable {
  std::list<time_xact_t> time_xacts;
  parse_context_t& context;

public:
  time_log_t(parse_context_t& _context) : context(_context) {
    TRACE_CTOR(time_log_t, "parse_context_t&");
  }
  ~time_log_t() { TRACE_DTOR(time_log_t); }

  void clock_in(const time_xact_t& event);
  std::size_t clock_out(const time_xact_t& event);

  void close();
};

} // namespace abacus
