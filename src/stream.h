/**
 * @addtogroup util
 */

/**
 * @file   stream.h
 *
 * @ingroup util
 *
 * @brief Output stream abstraction with file, console, and pager support.
 *
 * Abacus's output may go to one of three destinations:
 *
 * 1. **stdout** (the default) -- no special cleanup needed.
 * 2. **A file** (specified by `--output FILE`) -- the stream owns the
 *    `ofstream` and deletes it on close.
 * 3. **A pager** (specified by `--pager CMD`, or the `$PAGER` environment
 *    variable) -- Abacus forks a child process running the pager, pipes
 *    output to it, and waits for it to exit on close.
 *
 * `output_stream_t` encapsulates all three cases behind a single
 * `std::ostream*` interface.  Construction defaults to stdout; calling
 * `initialize()` with the appropriate arguments selects the destination.
 * The destructor (and `close()`) clean up file descriptors and child
 * processes as needed.
 */
#pragma once

#include "utils.h"

namespace abacus {

/**
 * @brief An output stream
 *
 * A stream to output in Abacus may be going to one of three places:
 * to stdout, to a file, or to a pager. Construct an output_stream_t and
 * the stream will automatically be cleaned up upon destruction.
 *
 * This class suffers from "else-if-heimer's disease," see Marshall
 * Cline's "C++ FAQ Lite". Arguably this should be three different
 * classes, but that introduces additional unneeded complications.
 */
class output_stream_t {
  output_stream_t& operator=(const output_stream_t&);

private:
  int pipe_to_pager_fd; ///< File descriptor of pipe to pager (-1 if not using a pager)
#if !defined(_WIN32) && !defined(__CYGWIN__)
  pid_t pager_pid; ///< PID of pager child process (-1 if not forked)
#endif

public:
  /**
   * A pointer to the ostream.  Don't delete this; the output_stream_t
   * class takes care of this.
   */
  std::ostream* os;

  /**
   * Construct a new output_stream_t.
   */
  output_stream_t()
      : pipe_to_pager_fd(-1),
#if !defined(_WIN32) && !defined(__CYGWIN__)
        pager_pid(-1),
#endif
        os(&std::cout) {
    TRACE_CTOR(output_stream_t, "");
  }

  /**
   * When copy-constructed, make the copy just be a new output stream.  This
   * allows large classes to rely on their default copy-constructor without
   * worrying about pointer copying within output_stream_t.
   */
  output_stream_t(const output_stream_t&)
      : pipe_to_pager_fd(-1),
#if !defined(_WIN32) && !defined(__CYGWIN__)
        pager_pid(-1),
#endif
        os(&std::cout) {
    TRACE_CTOR(output_stream_t, "copy");
  }

  /**
   * Destroys an output_stream_t.  This deletes the dynamically
   * allocated ostream, if necessary. It also closes output file
   * descriptor, if necessary.
   */
  ~output_stream_t() {
    TRACE_DTOR(output_stream_t);
    try {
      close();
    } catch (...) { // NOLINT(bugprone-empty-catch)
      // Destructors must not throw; swallow any exception from close()
    }
  }

  /**
   * Initialize the output stream object.
   *
   * @param output_file File to which to send output. If both this
   * and pager are set, output_file takes priority.
   *
   * @param pager_path Path to a pager. To not use a pager, leave this
   * empty.
   */
  void initialize(const optional<path>& output_file = none,
                  const optional<path>& pager_path = none);

  /**
   * Converter to a standard ostream.  This is used so that we can
   * stream directly to an object of type output_stream_t.
   */
  operator std::ostream&() { return *os; }

  /**
   * Flushing function.  A simple proxy for ostream's flush.
   */
  void flush() { os->flush(); }

  /**
   * Close the output stream, waiting on the pager process if necessary.
   */
  void close();
};

} // namespace abacus
