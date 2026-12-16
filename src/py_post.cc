/**
 * @file   py_post.cc
 * @brief  Python bindings for post_t -- individual transaction line items.
 * @ingroup python
 *
 * Exposes post_t to Python as the `abacus.Posting` class (inheriting from
 * JournalItem), along with PostingXData for extended report-time data.
 * A posting represents a single debit or credit within a transaction,
 * linking an account to an amount.  This binding provides access to the
 * posting's amount, cost, account, parent transaction, tags, dates, xdata,
 * and the reported_account used during report output.
 */

#include <system.hh>

#include "pyinterp.h"
#include "post.h"
#include "xact.h"

namespace abacus {

using namespace flags;
using namespace boost::python;

namespace {

/*--- Tag Query Wrappers ---*/

/// Overloads for has_tag/get_tag accepting string, mask, or mask+value_mask.
bool py_has_tag_1s(post_t& post, const string& tag) {
  return post.has_tag(tag);
}
bool py_has_tag_1m(post_t& post, const mask_t& tag_mask) {
  return post.has_tag(tag_mask);
}
bool py_has_tag_2m(post_t& post, const mask_t& tag_mask, const std::optional<mask_t>& value_mask) {
  return post.has_tag(tag_mask, value_mask);
}

std::optional<value_t> py_get_tag_1s(post_t& post, const string& tag) {
  return post.get_tag(tag);
}
std::optional<value_t> py_get_tag_1m(post_t& post, const mask_t& tag_mask) {
  return post.get_tag(tag_mask);
}
std::optional<value_t> py_get_tag_2m(post_t& post, const mask_t& tag_mask,
                                     const std::optional<mask_t>& value_mask) {
  return post.get_tag(tag_mask, value_mask);
}

/*--- XData and Account Wrappers ---*/

post_t::xdata_t& py_xdata(post_t& post) {
  return post.xdata();
}

account_t* py_reported_account(post_t& post) {
  return post.reported_account();
}

/*--- Virtual Posting Predicates ---*/

/// True when the posting uses a (parens) or [brackets] account.
bool py_post_is_virtual(const post_t& post) {
  return post.has_flags(POST_VIRTUAL);
}

} // unnamed namespace

void export_post() {
  scope().attr("POST_EXT_RECEIVED") = POST_EXT_RECEIVED;
  scope().attr("POST_EXT_HANDLED") = POST_EXT_HANDLED;
  scope().attr("POST_EXT_DISPLAYED") = POST_EXT_DISPLAYED;
  scope().attr("POST_EXT_DIRECT_AMT") = POST_EXT_DIRECT_AMT;
  scope().attr("POST_EXT_SORT_CALC") = POST_EXT_SORT_CALC;
  scope().attr("POST_EXT_COMPOUND") = POST_EXT_COMPOUND;
  scope().attr("POST_EXT_VISITED") = POST_EXT_VISITED;
  scope().attr("POST_EXT_MATCHES") = POST_EXT_MATCHES;
  scope().attr("POST_EXT_CONSIDERED") = POST_EXT_CONSIDERED;

  class_<post_t::xdata_t>("PostingXData")
#if 1
      .add_property("flags", &supports_flags<uint_least16_t>::flags,
                    &supports_flags<uint_least16_t>::set_flags)
      .def("has_flags", &supports_flags<uint_least16_t>::has_flags)
      .def("clear_flags", &supports_flags<uint_least16_t>::clear_flags)
      .def("add_flags", &supports_flags<uint_least16_t>::add_flags)
      .def("drop_flags", &supports_flags<uint_least16_t>::drop_flags)
#endif

      .add_property("visited_value", make_getter(&post_t::xdata_t::visited_value),
                    make_setter(&post_t::xdata_t::visited_value))
      .add_property("compound_value", make_getter(&post_t::xdata_t::compound_value),
                    make_setter(&post_t::xdata_t::compound_value))
      .add_property("total", make_getter(&post_t::xdata_t::total),
                    make_setter(&post_t::xdata_t::total))
      .add_property("count", make_getter(&post_t::xdata_t::count),
                    make_setter(&post_t::xdata_t::count))
      .add_property("date", make_getter(&post_t::xdata_t::date),
                    make_setter(&post_t::xdata_t::date))
      .add_property("datetime", make_getter(&post_t::xdata_t::datetime),
                    make_setter(&post_t::xdata_t::datetime))
      .add_property("account",
                    make_getter(&post_t::xdata_t::account, return_internal_reference<>()),
                    make_setter(&post_t::xdata_t::account, with_custodian_and_ward<1, 2>()))
      .add_property("sort_values", make_getter(&post_t::xdata_t::sort_values),
                    make_setter(&post_t::xdata_t::sort_values));

  scope().attr("POST_VIRTUAL") = POST_VIRTUAL;
  scope().attr("POST_MUST_BALANCE") = POST_MUST_BALANCE;
  scope().attr("POST_CALCULATED") = POST_CALCULATED;
  scope().attr("POST_COST_CALCULATED") = POST_COST_CALCULATED;

  class_<post_t, bases<item_t>>("Posting")
      //.def(init<account_t *>())

      .def("id", &post_t::id)
      .def("seq", &post_t::seq)

      .add_property("xact", make_getter(&post_t::xact, return_internal_reference<>()),
                    make_setter(&post_t::xact, with_custodian_and_ward<1, 2>()))
      .add_property("account", make_getter(&post_t::account, return_internal_reference<>()),
                    make_setter(&post_t::account, with_custodian_and_ward<1, 2>()))
      .add_property("amount", make_getter(&post_t::amount), make_setter(&post_t::amount))
      .add_property("cost", make_getter(&post_t::cost, return_value_policy<return_by_value>()),
                    make_setter(&post_t::cost, return_value_policy<return_by_value>()))
      .add_property("given_cost",
                    make_getter(&post_t::given_cost, return_value_policy<return_by_value>()),
                    make_setter(&post_t::given_cost, return_value_policy<return_by_value>()))
      .add_property("assigned_amount",
                    make_getter(&post_t::assigned_amount, return_value_policy<return_by_value>()),
                    make_setter(&post_t::assigned_amount, return_value_policy<return_by_value>()))

      .def("has_tag", py_has_tag_1s)
      .def("has_tag", py_has_tag_1m)
      .def("has_tag", py_has_tag_2m)
      .def("get_tag", py_get_tag_1s)
      .def("get_tag", py_get_tag_1m)
      .def("get_tag", py_get_tag_2m)

      .add_property("date", &post_t::date)
      .add_property("aux_date", &post_t::aux_date)

      .add_property("is_virtual", py_post_is_virtual)

      .def("must_balance", &post_t::must_balance)

      .def("lookup", &post_t::lookup)

      .def("valid", &post_t::valid)

      .def("has_xdata", &post_t::has_xdata)
      .def("clear_xdata", &post_t::clear_xdata)
      .def("xdata", py_xdata, return_internal_reference<>())

      //.def("add_to_value", &post_t::add_to_value)
      .def("set_reported_account", &post_t::set_reported_account)

      .def("reported_account", py_reported_account, return_internal_reference<>());
}

} // namespace abacus
