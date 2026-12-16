/**
 * @file   py_expr.cc
 * @brief  Python bindings for expr_t -- Abacus's expression evaluator.
 * @ingroup python
 *
 * Exposes expr_t to Python as the `abacus.Expr` class.  Expressions are
 * Abacus's calculation language used in format strings, value expressions,
 * and queries.  This binding allows constructing an expression from a
 * string, compiling it, evaluating it via __call__, and checking whether
 * the expression is a constant.
 */

#include <system.hh>

#include "pyinterp.h"

namespace abacus {

using namespace boost::python;

namespace {

/// Wrapper so that expr_t::calc() (which requires a scope) can be called
/// from Python via the __call__ protocol with no arguments.
value_t py_expr_call(expr_t& expr) {
  return expr.calc();
}
} // namespace

void export_expr() {
  class_<expr_t>("Expr")
      .def(init<string>())

      .def("__nonzero__", &expr_t::operator bool)
      .def("text", &expr_t::text)
      .def("set_text", &expr_t::set_text)

      //.def("parse", &expr_t::parse)

      .def("__call__", py_expr_call)
      .def("compile", &expr_t::compile)
      //.def("calc", &expr_t::calc)

      .def("is_constant", &expr_t::is_constant)

      //.def("constant_value", &expr_t::constant_value)
      ;
}

} // namespace abacus
