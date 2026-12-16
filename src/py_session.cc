/**
 * @file   py_session.cc
 * @brief  Python bindings for session_t -- the top-level Abacus session.
 * @ingroup python
 *
 * Exposes session_t to Python as the `abacus.Session` class and registers
 * module-level convenience functions (read_journal, read_journal_from_string,
 * close_journal_files).  The session manages journal file I/O and owns the
 * journal instance.  This binding also handles rebinding the module-level
 * `abacus.commodities` attribute when closing/reopening journal files so
 * that Python-held commodity references remain valid.
 */

#include <system.hh>

#include "pyinterp.h"
#include "pyutils.h"
#include "error.h"
#include "session.h"
#include "pool.h"

namespace abacus {

using namespace python;
using namespace boost::python;

namespace {

/*--- Module-level Convenience Functions ---*/

/// These free functions delegate to the global python_session, providing
/// a simpler API (abacus.read_journal) without requiring a Session object.
boost::shared_ptr<journal_t> py_read_journal(const string& pathname) {
  python_session->read_journal(path(pathname));
  return python_session->journal;
}

boost::shared_ptr<journal_t> py_read_journal_from_string(const string& data) {
  python_session->read_journal_from_string(data);
  return python_session->journal;
}

PyObject* py_error_context([[maybe_unused]] const session_t& session) {
  return str_to_py_unicode(error_context());
}
// After close_journal_files() replaces the commodity pool, rebind the
// module-level `abacus.commodities` attribute to the new pool.  Without
// this, any commodity_t* obtained from the old pool carries a graph_index
// into the old pool's Boost.Graph price-history; using it as `target` in
// find_price() on the new pool causes an out-of-bounds vertex() call and
// the this=0x0 segfault described in an earlier report.
void py_update_commodities() {
  object main_module = import("abacus");
  main_module.attr("commodities") = commodity_pool_t::current_pool;
}

/*--- Journal File Management ---*/

void py_close_journal_files() {
  python_session->close_journal_files();
  py_update_commodities();
}

void py_session_close_journal_files(session_t& session) {
  session.close_journal_files();
  py_update_commodities();
}

/*--- Session Method Wrappers ---*/

boost::shared_ptr<journal_t> py_session_read_journal(session_t& session, const string& pathname) {
  session.read_journal(path(pathname));
  return session.journal;
}

boost::shared_ptr<journal_t> py_session_read_journal_from_string(session_t& session,
                                                                 const string& data) {
  session.read_journal_from_string(data);
  return session.journal;
}

boost::shared_ptr<journal_t> py_session_read_journal_files(session_t& session) {
  session.read_journal_files();
  return session.journal;
}

boost::shared_ptr<journal_t> py_session_get_journal(session_t& session) {
  return session.journal;
}
} // namespace

void export_session() {
  class_<session_t, boost::noncopyable>("Session")
      .def("read_journal", py_session_read_journal)
      .def("read_journal_from_string", py_session_read_journal_from_string)
      .def("read_journal_files", py_session_read_journal_files)
      .def("close_journal_files", &py_session_close_journal_files)
      .def("journal", py_session_get_journal)
      .def("error_context", &py_error_context);

  scope().attr("session") = object(ptr(static_cast<session_t*>(python_session.get())));
  scope().attr("close_journal_files") = boost::python::make_function(&py_close_journal_files);
  scope().attr("read_journal") = boost::python::make_function(&py_read_journal);
  scope().attr("read_journal_from_string") =
      boost::python::make_function(&py_read_journal_from_string);
}

} // namespace abacus
