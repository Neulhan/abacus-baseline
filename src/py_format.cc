/**
 * @file   py_format.cc
 * @brief  Python bindings for format_t -- Abacus's output format strings.
 * @ingroup python
 *
 * Placeholder for the `abacus.Format` class binding.  The format_t type
 * handles Abacus's rich format string language (used for --format options),
 * but the Python binding is not yet implemented.  The export_format()
 * function is called during module initialization but currently registers
 * no classes or functions.
 */

#include <system.hh>

#include "pyinterp.h"

namespace abacus {

using namespace boost::python;

#if 0
#define EXC_TRANSLATOR(type)                                                                       \
  void exc_translate_##type(const type& err) {                                                     \
    PyErr_SetString(PyExc_ArithmeticError, err.what());                                            \
  }

//EXC_TRANSLATOR(format_error)
#endif

void export_format() {
#if 0
  class_< format_t > ("Format")
    ;
#endif

  // register_optional_to_python<amount_t>();

  // implicitly_convertible<string, amount_t>();

#if 0
#define EXC_TRANSLATE(type) register_exception_translator<type>(&exc_translate_##type);

  //EXC_TRANSLATE(format_error);
#endif
}

} // namespace abacus
