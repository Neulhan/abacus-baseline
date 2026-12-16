/**
 * @addtogroup data
 */

/**
 * @file   types.h
 *
 * @ingroup data
 */
#pragma once

#include <list>
#include <map>
#include <memory>
#include <string>

namespace abacus {

class post_t;
class xact_t;
class auto_xact_t;
class period_xact_t;
class account_t;

using posts_list = std::list<post_t*>;
using xacts_list = std::list<xact_t*>;
using auto_xacts_list = std::list<std::unique_ptr<auto_xact_t>>;
using period_xacts_list = std::list<period_xact_t*>;
using accounts_map = std::map<std::string, account_t*, std::less<>>;

} // namespace abacus
