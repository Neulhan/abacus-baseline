/**
 * @defgroup python Python API
 */

/**
 * @file   pyinterp.h
 *
 * @ingroup python
 *
 * @brief Basic type for Python API.
 */
#pragma once

#include "session.h"

#if HAVE_BOOST_PYTHON

namespace abacus {

class python_module_t : public scope_t, public noncopyable {
public:
  string module_name;
  boost::python::object module_object;
  boost::python::dict module_globals;

  explicit python_module_t(const string& name);
  explicit python_module_t(const string& name, boost::python::object obj);

  void import_module(const string& name, bool import_direct = false);

  virtual expr_t::ptr_op_t lookup(const symbol_t::kind_t kind, const string& name) override;

  void define_global(const string& name, boost::python::object obj) { module_globals[name] = obj; }

  virtual string description() override { return module_name; }
};

typedef std::map<PyObject*, std::shared_ptr<python_module_t>> python_module_map_t;

class python_interpreter_t : public session_t {
public:
  bool is_initialized;
  bool we_started_python;

  std::shared_ptr<python_module_t> main_module;
  python_module_map_t modules_map;

  std::shared_ptr<python_module_t> import_module(const string& name) {
    std::shared_ptr<python_module_t> mod(new python_module_t(name));
    if (name != "__main__")
      main_module->define_global(name, mod->module_object);
    return mod;
  }

  python_interpreter_t() : session_t(), is_initialized(false), we_started_python(false) {
    TRACE_CTOR(python_interpreter_t, "");
  }
  virtual ~python_interpreter_t() {
    TRACE_DTOR(python_interpreter_t);
    // Only shut down Python if we started it.  When abacus is loaded as a
    // Python extension module (via `import abacus`), the embedding
    // interpreter owns the runtime and will finalize it itself.
    if (is_initialized && we_started_python)
      Py_Finalize();
  }

  void initialize();
  void hack_system_paths();

  boost::python::object import_option(const string& name);

  enum py_eval_mode_t { PY_EVAL_EXPR, PY_EVAL_STMT, PY_EVAL_MULTI };

  boost::python::object eval(std::istream& in, py_eval_mode_t mode = PY_EVAL_EXPR);
  boost::python::object eval(const string& str, py_eval_mode_t mode = PY_EVAL_EXPR);
  boost::python::object eval(const char* c_str, py_eval_mode_t mode = PY_EVAL_EXPR) {
    return eval(string(c_str), mode);
  }

  value_t python_command(call_scope_t& scope);

  class functor_t {
    functor_t();

  protected:
    boost::python::object func;

  public:
    string name;

    functor_t(boost::python::object _func, const string& _name) : func(_func), name(_name) {
      TRACE_CTOR(functor_t, "boost::python::object, const string&");
    }
    functor_t(const functor_t& other) : func(other.func), name(other.name) {
      TRACE_CTOR(functor_t, "copy");
    }
    virtual ~functor_t() noexcept { TRACE_DTOR(functor_t); }
    virtual value_t operator()(call_scope_t& args);
  };

  option_t<python_interpreter_t>* lookup_option(const char* p);

  virtual expr_t::ptr_op_t lookup(const symbol_t::kind_t kind, const string& name) override;

  OPTION_(python_interpreter_t, import_, DO_() { parent->import_option(str); });
};

extern std::shared_ptr<python_interpreter_t> python_session;

} // namespace abacus

#endif // HAVE_BOOST_PYTHON
