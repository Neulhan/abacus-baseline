/*
 * @addtogroup python
 */

/**
 * @file   pyutils.h
 *
 * @ingroup python
 *
 * @brief Basic utilities for Python API.
 */
#pragma once

namespace abacus::python {

template <typename T, typename TfromPy>
struct object_from_python {
  object_from_python() {
    boost::python::converter::registry::insert(&TfromPy::convertible, &TfromPy::construct,
                                               boost::python::type_id<T>());
  }
};

template <typename T, typename TtoPy, typename TfromPy>
struct register_python_conversion {
  register_python_conversion() {
    boost::python::to_python_converter<T, TtoPy>();
    object_from_python<T, TfromPy>();
  }
};

template <typename T>
struct register_optional_to_python : public boost::noncopyable {
  // Converters for boost::optional<T> (still used by members declared with
  // unqualified `optional`, which resolves to boost::optional via
  // `using namespace boost` in utils.h)
  struct boost_optional_to_python {
    static PyObject* convert(const boost::optional<T>& value) {
      return boost::python::incref(value ? boost::python::to_python_value<T>()(*value)
                                         : boost::python::detail::none());
    }
  };

  struct boost_optional_from_python {
    static void* convertible(PyObject* source) {
      using namespace boost::python::converter;
      if (source == Py_None)
        return source;
      const registration& converters(registered<T>::converters);
      if (implicit_rvalue_convertible_from_python(source, converters)) {
        rvalue_from_python_stage1_data data = rvalue_from_python_stage1(source, converters);
        return data.convertible;
      }
      return nullptr;
    }

    static void construct(PyObject* source,
                          boost::python::converter::rvalue_from_python_stage1_data* data) {
      using namespace boost::python::converter;
      const T value = typename boost::python::extract<T>(source);
      void* storage = ((rvalue_from_python_storage<boost::optional<T>>*)data)->storage.bytes;
      if (source == Py_None)
        new (storage) boost::optional<T>();
      else
        new (storage) boost::optional<T>(value);
      data->convertible = storage;
    }
  };

  // Converters for std::optional<T> (used by explicitly migrated fields
  // like xact_t::code and wrapper function return types)
  struct std_optional_to_python {
    static PyObject* convert(const std::optional<T>& value) {
      return boost::python::incref(value ? boost::python::to_python_value<T>()(*value)
                                         : boost::python::detail::none());
    }
  };

  struct std_optional_from_python {
    static void* convertible(PyObject* source) {
      using namespace boost::python::converter;
      if (source == Py_None)
        return source;
      const registration& converters(registered<T>::converters);
      if (implicit_rvalue_convertible_from_python(source, converters)) {
        rvalue_from_python_stage1_data data = rvalue_from_python_stage1(source, converters);
        return data.convertible;
      }
      return nullptr;
    }

    static void construct(PyObject* source,
                          boost::python::converter::rvalue_from_python_stage1_data* data) {
      using namespace boost::python::converter;
      const T value = typename boost::python::extract<T>(source);
      void* storage = ((rvalue_from_python_storage<std::optional<T>>*)data)->storage.bytes;
      if (source == Py_None)
        new (storage) std::optional<T>();
      else
        new (storage) std::optional<T>(value);
      data->convertible = storage;
    }
  };

  explicit register_optional_to_python() {
    register_python_conversion<boost::optional<T>, boost_optional_to_python,
                               boost_optional_from_python>();
    register_python_conversion<std::optional<T>, std_optional_to_python,
                               std_optional_from_python>();
  }
};

template <typename T1, typename T2>
struct PairToTupleConverter {
  static PyObject* convert(const std::pair<T1, T2>& pair) {
    return boost::python::incref(boost::python::make_tuple(pair.first, pair.second).ptr());
  }
};

template <typename MapType>
struct map_value_type_converter {
  map_value_type_converter() {
    boost::python::to_python_converter<
        typename MapType::value_type,
        PairToTupleConverter<const typename MapType::key_type, typename MapType::mapped_type>>();
  }
};

template <typename T>
PyObject* str_to_py_unicode(const T& str) {
  return PyUnicode_FromString(str.c_str());
}

} // namespace abacus::python

// boost::python::register_ptr_to_python< std::shared_ptr<Base> >();
