/**
 * @file   emacs.cc
 * @brief  Implementation of Emacs Lisp s-expression output.
 *
 * @ingroup report
 *
 * This file produces output that Emacs's abacus-mode can read directly
 * as Lisp data.  The format is a nested alist where each transaction is
 * a list whose car is the transaction header and whose cdr contains the
 * posting entries.
 *
 * Date formatting supports three modes controlled by --lisp-date-format:
 *   - "epoch" / "seconds" -- Unix epoch seconds as an integer
 *   - Custom format string -- a quoted date string
 *   - Default (no option)  -- Emacs internal time representation
 *     `(HIGH LOW USEC)` where HIGH*65536 + LOW = epoch seconds
 */
#include <system.hh>
#include <boost/algorithm/string.hpp>
#include "emacs.h"
#include "xact.h"
#include "post.h"
#include "account.h"
#include "report.h"
#include "times.h"

namespace abacus {

/*--- Transaction Header ---*/

void format_emacs_posts::write_xact(xact_t& xact) {
  if (xact.pos)
    out << "\"" << escape_string(xact.pos->pathname->string()) << "\" " << xact.pos->beg_line
        << " ";
  else
    out << "\"\" " << -1 << " ";

  // Format the date according to the user's preference.  The default
  // Emacs time format (HIGH LOW 0) splits epoch seconds into two 16-bit
  // halves, which is the native Emacs internal time representation.
  if (report.HANDLED(lisp_date_format_)) {
    string date_format = report.HANDLER(lisp_date_format_).str();
    if (date_format == "epoch" || date_format == "seconds") {
      tm when = gregorian::to_tm(xact.date());
      std::time_t date = std::mktime(&when);
      out << date << " ";
    } else {
      out << "\"" << format_date(xact.date(), FMT_CUSTOM, date_format.c_str()) << "\" ";
    }
  } else {
    tm when = gregorian::to_tm(xact.date());
    std::time_t date = std::mktime(&when);
    out << "(" << (date / 65536) << " " << (date % 65536) << " 0) ";
  }

  if (xact.code)
    out << "\"" << escape_string(*xact.code) << "\" ";
  else
    out << "nil ";

  if (xact.payee.empty())
    out << "nil";
  else
    out << "\"" << escape_string(xact.payee) << "\"";

  out << "\n";
}

/*--- Posting Output ---*/

void format_emacs_posts::operator()(post_t& post) {
  if (!post.has_xdata() || !post.xdata().has_flags(POST_EXT_DISPLAYED)) {
    // Manage the nesting structure: start a new transaction group or
    // continue the current one.
    if (!last_xact) {
      out << "((";
      write_xact(*post.xact);
    } else if (post.xact != last_xact) {
      out << ")\n (";
      write_xact(*post.xact);
    } else {
      out << "\n";
    }

    // Each posting is a list: (LINE-NUM "ACCOUNT" "AMOUNT" STATE ["COST"] ["NOTE"])
    if (post.pos)
      out << "  (" << post.pos->beg_line << " ";
    else
      out << "  (" << -1 << " ";

    out << "\"" << escape_string(post.reported_account()->fullname()) << "\" \""
        << escape_string(post.amount) << "\"";

    // Clearing state: nil = uncleared, t = cleared, pending = pending
    switch (post.state()) {
    case item_t::UNCLEARED:
      out << " nil";
      break;
    case item_t::CLEARED:
      out << " t";
      break;
    case item_t::PENDING:
      out << " pending";
      break;
    }

    if (post.cost)
      out << " \"" << escape_string(*post.cost) << "\"";
    if (post.note)
      out << " \"" << escape_string(*post.note) << "\"";
    out << ")";

    last_xact = post.xact;

    post.xdata().add_flags(POST_EXT_DISPLAYED);
  }
}

/*--- String Escaping ---*/

string format_emacs_posts::escape_string(string raw) {
  replace_all(raw, "\\", "\\\\");
  replace_all(raw, "\"", "\\\"");
  return raw;
}

} // namespace abacus
