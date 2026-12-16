set(ABACUS_CLI_SOURCES
  global.cc
  main.cc)

set(ABACUS_SOURCES
  stats.cc
  generate.cc
  csv.cc
  convert.cc
  draft.cc
  emacs.cc
  ptree.cc
  print.cc
  output.cc
  precmd.cc
  chain.cc
  filters.cc
  report.cc
  select.cc
  session.cc
  option.cc
  lookup.cc
  compare.cc
  iterators.cc
  timelog.cc
  textual.cc
  textual_directives.cc
  textual_xacts.cc
  temps.cc
  journal.cc
  account.cc
  xact.cc
  post.cc
  item.cc
  metadata.cc
  format.cc
  query.cc
  scope.cc
  expr.cc
  op.cc
  parser.cc
  token.cc
  value.cc
  balance.cc
  quotes.cc
  history.cc
  pool.cc
  annotate.cc
  commodity.cc
  amount.cc
  stream.cc
  mask.cc
  times.cc
  error.cc
  utils.cc
  wcwidth.cc
  sha512.cc)

if(HAVE_GPGME)
  list(APPEND ABACUS_SOURCES
    gpgme.cc)
endif()

if(HAVE_BOOST_PYTHON)
  list(APPEND ABACUS_SOURCES
    py_account.cc
    py_amount.cc
    py_balance.cc
    py_commodity.cc
    py_expr.cc
    py_format.cc
    py_item.cc
    py_journal.cc
    py_post.cc
    py_session.cc
    py_times.cc
    py_utils.cc
    py_value.cc
    py_xact.cc
    pyinterp.cc
    pyabacus.cc)
endif()

set(ABACUS_INCLUDES
  account.h
  amount.h
  annotate.h
  balance.h
  chain.h
  commodity.h
  compare.h
  context.h
  convert.h
  csv.h
  draft.h
  emacs.h
  error.h
  expr.h
  exprbase.h
  filters.h
  flags.h
  format.h
  generate.h
  global.h
  gpgme.h
  history.h
  item.h
  iterators.h
  journal.h
  lookup.h
  mask.h
  metadata.h
  op.h
  option.h
  output.h
  parser.h
  pool.h
  post.h
  precmd.h
  predicate.h
  print.h
  pstream.h
  ptree.h
  pyinterp.h
  pyutils.h
  query.h
  quotes.h
  report.h
  scope.h
  select.h
  session.h
  stats.h
  stream.h
  temps.h
  timelog.h
  times.h
  token.h
  unistring.h
  utils.h
  value.h
  xact.h
  ${PROJECT_BINARY_DIR}/abacus.hh
  ${PROJECT_BINARY_DIR}/system.hh)

# Windows provides no strptime(), so supply our own.
if(WIN32 OR CYGWIN)
  list(APPEND ABACUS_INCLUDES
    strptime.h)
  list(APPEND ABACUS_SOURCES
    strptime.cc)
endif()

if(CMAKE_BUILD_TYPE STREQUAL "Debug")
  if(CMAKE_CXX_COMPILER_ID STREQUAL "Clang")
    add_compile_options(
      # -Weverything
      # -Wno-disabled-macro-expansion
      # -Wno-padded
      # -Wno-weak-vtables
      # -Wno-exit-time-destructors
      # -Wno-global-constructors
      # -Wno-switch-enum
      # -Wno-missing-prototypes
      # -Wno-missing-noreturn
      # -Wno-unused-parameter
      # -Wno-c++98-compat
      # -fno-limit-debug-info
      -Wno-\#pragma-messages
      -Wno-unused-local-typedef
      --system-header-prefix=include/boost/
      --system-header-prefix=boost/)
  elseif(CMAKE_CXX_COMPILER_ID STREQUAL "GNU")
    add_compile_options(
      -pedantic
      -Wall
      -Winvalid-pch
      -Wextra
      -Wcast-align
      -Wcast-qual
      -Wfloat-equal
      -Wmissing-field-initializers
      -Wno-endif-labels
      -Wno-overloaded-virtual
      -Wsign-compare
      -Wsign-promo
      -Wwrite-strings
      -Wno-unused-parameter
      -Wno-old-style-cast
      -Wno-deprecated
      -Wno-strict-aliasing)
  endif()
endif()

include(GNUInstallDirs)

if(BUILD_LIBRARY)
  set(CMAKE_INSTALL_RPATH "${CMAKE_INSTALL_PREFIX}/${CMAKE_INSTALL_LIBDIR}")
  add_library(libabacus SHARED ${ABACUS_SOURCES})
  add_abacus_library_dependencies(libabacus)
  set_target_properties(libabacus PROPERTIES
    OUTPUT_NAME "abacus"
    VERSION ${Abacus_VERSION_MAJOR}
    SOVERSION ${Abacus_VERSION_MAJOR})
  set_source_files_properties(
    ${ABACUS_CLI_SOURCES} PROPERTIES COMPILE_FLAGS "-fPIC")

  add_executable(abacus ${ABACUS_CLI_SOURCES})
  target_link_libraries(abacus libabacus)
  if(HAVE_GPGME)
    target_link_libraries(abacus Gpgmepp)
  endif()

  if(HAVE_BOOST_PYTHON)
    target_link_libraries(abacus ${Python_LIBRARIES})
  endif()

  install(TARGETS libabacus DESTINATION ${CMAKE_INSTALL_LIBDIR})
  install(FILES ${ABACUS_INCLUDES}
    DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}/abacus)
else()
  add_executable(abacus ${ABACUS_SOURCES} main.cc global.cc)
  add_abacus_library_dependencies(abacus)
endif()

# Precompiled headers for system.hh significantly reduce build times.
# This is enabled for all build types (Debug, Release, RelWithDebInfo, etc.)
# via the PRECOMPILE_SYSTEM_HH option. CMake's target_precompile_headers
# (available since CMake 3.16) handles PCH generation and reuse automatically.
if(PRECOMPILE_SYSTEM_HH)
  if(BUILD_LIBRARY)
    target_precompile_headers(libabacus PRIVATE ${PROJECT_BINARY_DIR}/system.hh)
    target_precompile_headers(abacus REUSE_FROM libabacus)
  else()
    target_precompile_headers(abacus PRIVATE ${PROJECT_BINARY_DIR}/system.hh)
  endif()
endif()

if(USE_PYTHON)
  if(Python_SITEARCH)
    if(WIN32 AND NOT CYGWIN)
      set(_abacus_python_module_name "abacus.pyd")
    elseif(CMAKE_SYSTEM_NAME STREQUAL Darwin)
      set(_abacus_python_module_name "abacus.so")
    else()
      set(_abacus_python_module_name "abacus${CMAKE_SHARED_LIBRARY_SUFFIX}")
    endif()

    # Allow packagers to override where the Python module is installed.
    # By default this uses Python's site-packages, but systems like Homebrew
    # may need to install under CMAKE_INSTALL_PREFIX instead.
    set(ABACUS_PYTHON_INSTALL_DIR "${Python_SITEARCH}" CACHE PATH
      "Directory to install the abacus Python module into")

    # FIXME: symlink would be sufficient:
    # maybe using install(CODE "...") and
    # execute_process(COMMAND "${CMAKE_COMMAND}" -E create_symlink ...).
    # Windows will need a special case due to not supporting symlinks.
    add_custom_command(
      TARGET libabacus POST_BUILD
      COMMAND ${CMAKE_COMMAND} -E copy_if_different
      $<TARGET_FILE:libabacus> "${CMAKE_BINARY_DIR}/${_abacus_python_module_name}")

    # Security fix for an earlier report / Debian #1138597: the module above is a copy
    # of the build-tree libabacus installed via install(PROGRAMS ...), so CMake
    # never rewrites its RPATH at install time the way it does for
    # install(TARGETS ...).  The build-tree RPATH -- which CMake pads with empty
    # entries to reserve room for the longer install RPATH -- would otherwise
    # leak into the installed module, and ELF loaders treat an empty
    # RPATH/RUNPATH element as the current working directory.  Strip the RPATH
    # from the copied module so the installed artifact cannot be hijacked by a
    # library planted in CWD.  ELF-only: macOS (Mach-O) and Windows (PE) use
    # different mechanisms and are not affected.
    if(UNIX AND NOT APPLE)
      add_custom_command(
        TARGET libabacus POST_BUILD
        COMMAND ${CMAKE_COMMAND}
          "-DABACUS_PYTHON_MODULE=${CMAKE_BINARY_DIR}/${_abacus_python_module_name}"
          -P "${CMAKE_SOURCE_DIR}/cmake/SanitizeModuleRPath.cmake"
        COMMENT "Stripping insecure RPATH from abacus Python module (an earlier report)")
    endif()

    # Use PROGRAMS (not FILES) so the installed Python extension module has
    # executable permissions (mode 755).  Fedora and other distributions
    # require dynamic libraries to be installed with the executable bit set.
    install(
      PROGRAMS "${CMAKE_BINARY_DIR}/${_abacus_python_module_name}"
      DESTINATION "${ABACUS_PYTHON_INSTALL_DIR}")
  else()
    message(WARNING "Python_SITEARCH not set. Will not install python module.")
  endif()
endif()

install(TARGETS abacus DESTINATION ${CMAKE_INSTALL_BINDIR})

### CMakeLists.txt ends here
