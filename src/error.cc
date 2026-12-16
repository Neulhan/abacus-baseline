#include <system.hh>

#include "utils.h"

#if HAVE_GPGME
#include "gpgme.h"
#endif

/**
 * @file   error.cc
 *
 * @ingroup util
 *
 * @brief Error context management and source location formatting.
 *
 * Implements the error context stack and the helper functions that format
 * file positions, source line caret indicators, and raw source text excerpts
 * for inclusion in error messages.  These are used throughout the parser to
 * provide the user with precise information about where an error occurred
 * in their journal file.
 */

namespace abacus {

/*--- Error context buffer ---*/

thread_local std::ostringstream _ctxt_buffer;
thread_local std::ostringstream _desc_buffer;

string error_context() {
  string context = _ctxt_buffer.str(); // NOLINT(bugprone-unused-local-non-trivial-variable)
  _ctxt_buffer.clear();
  _ctxt_buffer.str("");
  return context;
}

string file_context(const path& file, const std::size_t line) {
  std::ostringstream buf;
  buf << '"' << file.string() << "\", line " << line << ":";
  return buf.str();
}

/*--- Source location formatting ---*/

string line_context(const string& line, const string::size_type pos,
                    const string::size_type end_pos) {
  std::ostringstream buf;
  buf << "  " << line << "\n";

  if (pos != 0) {
    buf << "  ";
    if (end_pos == 0) {
      for (string::size_type i = 0; i < pos; i += 1)
        buf << " ";
      buf << "^";
    } else {
      for (string::size_type i = 0; i < end_pos; i += 1) {
        if (i >= pos)
          buf << "^";
        else
          buf << " ";
      }
    }
  }
  return buf.str();
}

string source_context(const path& file, const std::istream::pos_type pos,
                      const std::istream::pos_type end_pos, const string& prefix) {
  const std::streamoff len = end_pos - pos;
  if (!len || file.empty())
    return _("<no source context>");

  assert(len > 0);

  // Limit the amount of source text shown in error context to avoid unbounded
  // memory allocation for very large transactions (e.g. equity reports).
  const std::streamoff MAX_CONTEXT_DISPLAY = 4096;
  const bool truncated = len > MAX_CONTEXT_DISPLAY;
  const std::streamoff read_len = truncated ? MAX_CONTEXT_DISPLAY : len;

  std::ostringstream out;

  std::unique_ptr<std::istream> in(
#if HAVE_GPGME
      decrypted_stream_t::open_stream(file)
#else
      new ifstream(file, std::ios::binary)
#endif
  );
  in->seekg(pos, std::ios::beg);

  std::vector<char> buf(static_cast<std::size_t>(read_len) + 1);
  in->read(buf.data(), static_cast<std::streamsize>(read_len));
  const std::streamsize got = in->gcount();
  buf[static_cast<std::ptrdiff_t>(got)] = '\0';

  string content(buf.data(), static_cast<std::size_t>(got));
  std::vector<string> lines;
  boost::split(lines, content, boost::is_any_of("\r\n"), boost::token_compress_on);

  bool first = true;
  for (const string& line : lines) {
    if (line.empty())
      continue;
    if (first)
      first = false;
    else
      out << '\n';
    out << prefix << line;
  }

  if (truncated)
    out << '\n' << prefix << "...(context truncated)";

  return out.str();
}

} // namespace abacus
