#include <abacus.hh>

#include "pyinterp.h"
#include "report.h"

using namespace boost::python;

namespace abacus {
extern void initialize_for_python();
}

namespace {

/// Callback registered with Python's `atexit` module to drop the global
/// python_session while the interpreter is still fully alive.  When abacus
/// is loaded as a Python extension module, the shared_ptr would otherwise
/// be destroyed by C++ static destructors after Py_Finalize has already
/// released the GIL, causing boost::python::object destructors to crash
/// while decrementing refcounts on torn-down Python objects.
///
/// This function is exposed to Python as `abacus._release_session`.
void release_python_session() {
  abacus::python_session.reset();
}

} // namespace

BOOST_PYTHON_MODULE(abacus) {
  using namespace abacus;

  scope().attr("__author__") = "Jane Doe <author@example.com>";
  scope().attr("__version__") = Abacus_VERSION;
  scope().attr("__date__") = Abacus_VERSION_DATE;
  scope().attr("__doc__") =
      "Python API Documentation\n\n"
      "Documentation of the Abacus Python API is an ongoing process and you are invited\n"
      "to help out and contribute. In case you find this documentation incorrect,\n"
      "incomplete, unclear, or lacking please open a pull request at\n"
      "<removed-url>";

#if !DEBUG_MODE
  docstring_options doc_options;
  doc_options.disable_cpp_signatures();
#endif

  if (!python_session.get())
    python_session.reset(new python_interpreter_t);

  set_session_context(python_session.get());

  // When imported as a standalone Python module (not via the abacus CLI),
  // global_scope_t is never created, so default_scope and empty_scope are
  // still null.  Initialize them here, before initialize_for_python() calls
  // export_session(), so that export_session() captures the correct and
  // stable python_session pointer.  Without this, a second python_session
  // reset inside initialize_for_python() would replace the object whose raw
  // pointer was already registered as the Python `session` attribute, leaving
  // it dangling (an earlier report).
  if (!scope_t::default_scope) {
    std::shared_ptr<session_t> session_ptr = python_session;
    scope_t::default_scope = new report_t(*session_ptr);
    scope_t::empty_scope   = new empty_scope_t;
  }

  initialize_for_python();

  // Register release_python_session with Python's `atexit` module so the
  // shared_ptr is dropped before Py_Finalize runs.  Py_AtExit callbacks
  // fire during finalization when the GIL has already been released, so
  // destroying boost::python objects there is unsafe; atexit callbacks run
  // earlier, while the interpreter is fully alive.  Without this, static
  // C++ destructors tear down python_session after Python is gone,
  // crashing in boost::python object destructors (an earlier report).
  object release_fn = make_function(&release_python_session);
  scope().attr("_release_session") = release_fn;
  try {
    import("atexit").attr("register")(release_fn);
  } catch (const error_already_set&) {
    PyErr_Clear();
  }
}
