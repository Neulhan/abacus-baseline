/**
 * @file   scope.cc
 * @brief  Implementation of scope hierarchy: symbol tables and argument resolution.
 *
 * @ingroup expr
 *
 * This file contains the implementations that cannot be inlined:
 * - Global scope pointers (default_scope, empty_scope).
 * - symbol_scope_t::define/lookup -- local symbol table management.
 * - call_scope_t::resolve -- lazy argument evaluation with type coercion.
 */

#include <system.hh>

#include "scope.h"

namespace abacus {

/*--- Global Scope Pointers ---*/

scope_t* scope_t::default_scope = nullptr;
empty_scope_t* scope_t::empty_scope = nullptr;

/*--- Symbol Table Management (symbol_scope_t) ---*/

void symbol_scope_t::define(const symbol_t::kind_t kind, const string& name,
                            const expr_t::ptr_op_t& def) {
  DEBUG("scope.symbols", "Defining '" << name << "' = " << def << " in " << this);

  // Lazily create the symbol map on first definition.
  if (!symbols)
    symbols = symbol_map();

  // Attempt to insert; if a symbol with the same (kind, name) already
  // exists, erase the old entry and re-insert with the new definition.
  auto [iter, inserted] = symbols->insert(symbol_map::value_type(symbol_t(kind, name, def), def));
  if (!inserted) {
    auto i = symbols->find(symbol_t(kind, name));
    assert(i != symbols->end());
    symbols->erase(i);

    auto [iter2, inserted2] =
        symbols->insert(symbol_map::value_type(symbol_t(kind, name, def), def));
    if (!inserted2)
      throw_(compile_error, _f("Redefinition of '%1%' in the same scope") % name);
  }
}

/// Look up a symbol: check the local table first, then delegate to parent.
expr_t::ptr_op_t symbol_scope_t::lookup(const symbol_t::kind_t kind, const string& name) {
  if (symbols) {
    DEBUG("scope.symbols", "Looking for '" << name << "' in " << this);
    symbol_map::const_iterator i = symbols->find(symbol_t(kind, name));
    if (i != symbols->end()) {
      DEBUG("scope.symbols", "Found '" << name << "' in " << this);
      return (*i).second;
    }
  }
  return child_scope_t::lookup(kind, name);
}

/*--- Lazy Argument Resolution (call_scope_t) ---*/

/**
 * Resolve a function argument at @p index, evaluating it lazily if needed.
 *
 * Function arguments may arrive as unevaluated expression trees wrapped in
 * value_t::ANY.  On first access, resolve() evaluates the expression within
 * a context_scope_t that carries the desired type hint, then stores the
 * result back into @c args so subsequent accesses are free.
 *
 * If @p required is true and the evaluated result does not match the
 * expected @p context type, a calc_error is thrown.
 */
value_t& call_scope_t::resolve(const std::size_t index, value_t::type_t context,
                               const bool required) {
  if (index >= args.size())
    throw_(calc_error, _("Too few arguments to function"));

  value_t& value(args[index]);
  if (value.is_any()) {
    context_scope_t scope(*this, context, required);
    value = as_expr(value)->calc(scope, locus, depth);
    if (required && !value.is_type(context))
      throw_(calc_error, _f("Expected %1% for argument %2%, but received %3%") %
                             value.label(context) % index % value.label());
  }
  return value;
}

} // namespace abacus
