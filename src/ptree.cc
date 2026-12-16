#include <abacus.hh>

#include "ptree.h"
#include "xact.h"
#include "post.h"
#include "account.h"
#include "session.h"
#include "report.h"

/**
 * @file   ptree.cc
 *
 * @ingroup report
 *
 * @brief Property tree XML serialization implementation.
 *
 * Implements `format_ptree::flush()` (which builds and writes the XML
 * document) and `format_ptree::operator()` (which collects postings
 * and their associated commodities and transactions during the report
 * pipeline traversal).
 */

namespace abacus {

/*--- Helper predicates ---*/

namespace {
/// Predicate: returns true if the account (or any of its children)
/// was visited during the report pass.  Used to filter the account
/// hierarchy in the XML output so that only relevant accounts appear.
bool account_visited_p(const account_t& acct) {
  return ((acct.has_xdata() && acct.xdata().has_flags(ACCOUNT_EXT_VISITED)) ||
          acct.children_with_flags(ACCOUNT_EXT_VISITED));
}
} // namespace

/*--- format_ptree implementation ---*/

void format_ptree::flush() {
  std::ostream& out(report.output_stream);

  property_tree::ptree pt;

  pt.put("abacus.<xmlattr>.version",
         lexical_cast<string>((Abacus_VERSION_MAJOR << 16) | (Abacus_VERSION_MINOR << 8) |
                              Abacus_VERSION_PATCH));

  property_tree::ptree& ct(pt.put("abacus.commodities", ""));
  for (const auto& pair : commodities)
    put_commodity(ct.add("commodity", ""), *pair.second, true);

  property_tree::ptree& at(pt.put("abacus.accounts", ""));
  put_account(at.add("account", ""), *report.session.journal->master, account_visited_p);

  property_tree::ptree& tt(pt.put("abacus.transactions", ""));
  for (const xact_t* xact : transactions) {
    property_tree::ptree& t(tt.add("transaction", ""));
    put_xact(t, *xact);

    property_tree::ptree& post_tree(t.put("postings", ""));
    for (const post_t* post : xact->posts)
      if (post->has_xdata() && post->xdata().has_flags(POST_EXT_VISITED))
        put_post(post_tree.add("posting", ""), *post);
  }

  switch (format) {
  case FORMAT_XML:
    auto indented = property_tree::xml_writer_make_settings<std::string>(' ', 2);
    property_tree::write_xml(out, pt, indented);
    out << '\n';
    break;
  }
}

void format_ptree::operator()(post_t& post) {
  assert(post.xdata().has_flags(POST_EXT_VISITED));

  commodities.insert(commodities_pair(post.amount.commodity().symbol(), &post.amount.commodity()));

  auto [iter, inserted] = transactions_set.insert(post.xact);
  if (inserted) // we haven't seen this transaction before
    transactions.push_back(post.xact);
}

} // namespace abacus
