/**
 * @file   main.cc
 *
 * @brief The application entry point.
 *
 * This file contains main() and orchestrates the three execution modes:
 *
 *   1. **Script mode** (--script FILE): Read commands from a file, one
 *      per line, executing each as if typed at the REPL.  Blank lines
 *      and lines beginning with '#' are skipped.
 *
 *   2. **Batch mode** (default): Parse command-line arguments for a
 *      single command verb and execute it.  This is the normal invocation
 *      path for commands like "abacus -f journal.dat balance".
 *
 *   3. **REPL mode** (no verb): Display the version banner, load journal
 *      data, and enter an interactive read-eval-print loop.  Supports
 *      readline/editline history when available.
 *
 * The startup sequence before mode dispatch is:
 *   - handle_debug_options() for --debug/--trace/--verify
 *   - Signal handler installation (SIGINT, SIGPIPE)
 *   - global_scope_t construction (reads env, init file)
 *   - Command-line argument parsing
 *
 * On exit, full cleanup (destructors, memory tracing shutdown) is only
 * performed when --verify is active.  Otherwise, the process exits
 * immediately and lets the OS reclaim resources, which is significantly
 * faster for normal usage.
 */

#include <system.hh>

#include "global.h" // This is where the meat of main() is, which
                    // was moved there for the sake of clarity here
#include "session.h"

#if HAVE_BOOST_NOWIDE
#include <boost/nowide/args.hpp>
#endif

#if HAVE_EDIT
#include <editline/readline.h>
#elif HAVE_READLINE
#include <readline/readline.h>
#include <readline/history.h>
#endif

using namespace abacus;

int main(int argc, char* argv[], char* envp[]) {
  int status = 1;

#if HAVE_BOOST_NOWIDE
  boost::nowide::args a(argc, argv); // Fix command-line encoding on Windows
#endif

  /*--- Phase 1: Early initialization ---*/

  // The very first thing we do is handle some very special command-line
  // options, since they affect how the environment is setup:
  //
  //   --verify            ; turns on memory tracing
  //   --verbose           ; turns on logging
  //   --debug CATEGORY    ; turns on debug logging
  //   --trace LEVEL       ; turns on trace logging
  //   --memory            ; turns on memory usage tracing
  //   --init-file         ; directs abacus to use a different init file
  handle_debug_options(argc, argv);
#if VERIFY_ON
  IF_VERIFY() initialize_memory_tracing();
#endif

  INFO("Abacus starting");

  // Initialize global Boost/C++ environment
  std::ios::sync_with_stdio(false);

  std::signal(SIGINT, sigint_handler);
#if !defined(_WIN32) && !defined(__CYGWIN__)
  std::signal(SIGPIPE, sigpipe_handler);
#endif

#if HAVE_GETTEXT
  ::textdomain("abacus");
#endif

  /*--- Phase 2: Session and argument processing ---*/

  global_scope_t* global_scope = nullptr;

  try {
    // Create the session object, which maintains nearly all state relating to
    // this invocation of Abacus; and register all known journal parsers.
    global_scope = new global_scope_t(envp);
    global_scope->session().set_flush_on_next_data_file(true);

    // Construct an STL-style argument list from the process command arguments
    strings_list args;
    for (int i = 1; i < argc; i++)
      args.push_back(argv[i]);

    // Look for options and a command verb in the command-line arguments
    bind_scope_t bound_scope(*global_scope, global_scope->report());
    args = global_scope->read_command_arguments(bound_scope, args);

    /*--- Phase 3: Mode dispatch ---*/

    if (global_scope->HANDLED(script_)) {
      // Script mode: execute commands from a file, one per line
      global_scope->session().read_journal_files();

      status = 0;

      ifstream in(global_scope->HANDLER(script_).str());
      while (status == 0 && !in.eof()) {
        char line[1024];
        in.getline(line, 1023);

        char* p = skip_ws(line);
        if (*p && *p != '#')
          status = global_scope->execute_command_wrapper(split_arguments(p), true);
      }
    } else if (!args.empty()) {
      // Batch mode: execute the single command from the command line
      status = global_scope->execute_command_wrapper(args, false);
    } else {
      // REPL mode: interactive command loop
      global_scope->show_version_info(std::cout);

      global_scope->session().read_journal_files();

      bool exit_loop = false;

#if HAVE_EDIT || HAVE_READLINE
      rl_readline_name = const_cast<char*>("Abacus");
      // TODO: rl_attempted_completion_function = abacus_completion;

      while (char* p = readline(global_scope->prompt_string().c_str())) {
        char* expansion = nullptr;
        int result;

        result = history_expand(skip_ws(p), &expansion);

        if (result < 0 || result == 2) {
          std::string bad_ref(p ? p : "");
          if (expansion)
            std::free(expansion);
          std::free(p);
          throw_(std::logic_error, _f("Failed to expand history reference '%1%'") % bad_ref);
        } else if (expansion) {
          add_history(expansion);
        }

#else // HAVE_EDIT || HAVE_READLINE

      while (!std::cin.eof()) {
        std::cout << global_scope->prompt_string();
        char line[1024];
        std::cin.getline(line, 1023);

        char* p = skip_ws(line);

#endif // HAVE_EDIT || HAVE_READLINE

        check_for_signal();

        if (*p && *p != '#') {
          if (std::strncmp(p, "quit", 4) == 0)
            exit_loop = true;
          else
            global_scope->execute_command_wrapper(split_arguments(p), true);
        }

#if HAVE_EDIT || HAVE_READLINE
        if (expansion)
          std::free(expansion);
        std::free(p);
#endif

        if (exit_loop)
          break;
      }

      status = 0; // report success
    }
  } catch (const std::exception& err) {
    if (global_scope)
      global_scope->report_error(err);
    else
      std::cerr << "Exception during initialization: " << err.what() << '\n';
  } catch (const error_count& errors) {
    // Used for a "quick" exit, and is used only if help text (such as
    // --help or --version) was displayed
    status = boost::numeric_cast<int>(errors.count);
  }

  /*--- Phase 4: Shutdown ---*/

  // If memory verification is being performed (which can be very slow), clean
  // up everything by closing the session and deleting the session object, and
  // then shutting down the memory tracing subsystem.  Otherwise, let it all
  // leak because we're about to exit anyway.
  IF_VERIFY() {
    checked_delete(global_scope);

    INFO("Abacus ended (Boost/libstdc++ may still hold memory)");
#if VERIFY_ON
    shutdown_memory_tracing();
#endif
  }
  else {
    if (global_scope)
      global_scope->quick_close();
    INFO("Abacus ended"); // let global_scope leak!
  }

  // Return the final status to the operating system, either 1 for error or 0
  // for a successful completion.
  return status;
}

// main.cc ends here.
