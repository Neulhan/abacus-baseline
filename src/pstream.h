/**
 * @addtogroup util
 */

/**
 * @file   pstream.h
 *
 * @ingroup util
 *
 * @brief An input stream backed by an in-memory character buffer.
 *
 * `ptristream` wraps a raw `char*` buffer as a standard `std::istream`,
 * allowing existing parsing code (which expects istream references) to
 * operate on in-memory data without copying into a `std::istringstream`.
 *
 * This is used when Abacus needs to parse expressions or data that has
 * already been read into memory (e.g., from a pipe, a Python binding
 * call, or an interactive command).  The stream supports seeking
 * (`seekg`) so that the parser can backtrack when needed.
 *
 * Note: despite the file name suggesting "process stream" (popen),
 * this class is actually a pointer-to-memory input stream.  The pager
 * subprocess functionality lives in `stream.h`/`stream.cc`.
 */
#pragma once

// #include <istream>
// #include <streambuf>

namespace abacus {

/**
 * @brief An istream that reads from a raw character pointer.
 *
 * Wraps an existing `char*` buffer and length as a `std::istream`.
 * The buffer is not owned or copied -- the caller must ensure it
 * outlives the stream.  Seeking is supported (beg, cur, end).
 */
class ptristream : public std::istream {
  /// Custom streambuf that reads from a fixed memory region.
  class ptrinbuf : public std::streambuf {
    ptrinbuf(const ptrinbuf&);
    ptrinbuf& operator=(const ptrinbuf&);

  protected:
    char* ptr;       ///< Pointer to the beginning of the buffer
    std::size_t len; ///< Length of the buffer in bytes

  public:
    ptrinbuf(char* _ptr, std::size_t _len) : ptr(_ptr), len(_len) {
      if (*ptr && len == 0)
        len = std::strlen(ptr);

      setg(ptr,        // beginning of putback area
           ptr,        // read position
           ptr + len); // end position

      TRACE_CTOR(ptrinbuf, "char *, std::size_t");
    }
    ~ptrinbuf() noexcept override { TRACE_DTOR(ptrinbuf); }

  protected:
    int_type underflow() override {
      // is read position before end of buffer?
      if (gptr() < egptr())
        return traits_type::to_int_type(*gptr());
      else
        return EOF;
    }

    pos_type seekoff(off_type off, ios_base::seekdir way, ios_base::openmode) override {
      // cast to avoid gcc '-Wswitch' warning
      // as ios_base::beg/cur/end are not necessarily values of 'way' enum type ios_base::seekdir
      // based on https://svn.boost.org/trac/boost/ticket/7644
      switch (static_cast<int>(way)) {
      case std::ios::beg: {
        std::streamoff new_pos = std::max(std::streamoff(0), std::min(off, std::streamoff(len)));
        setg(ptr, ptr + new_pos, ptr + len);
        break;
      }
      case std::ios::cur: {
        std::streamoff cur_off = gptr() - ptr;
        std::streamoff new_pos =
            std::max(std::streamoff(0), std::min(cur_off + off, std::streamoff(len)));
        setg(ptr, ptr + new_pos, ptr + len);
        break;
      }
      case std::ios::end: {
        std::streamoff new_pos =
            std::max(std::streamoff(0), std::min(std::streamoff(len) + off, std::streamoff(len)));
        setg(ptr, ptr + new_pos, ptr + len);
        break;
      }
      }
      return pos_type(gptr() - ptr);
    }
  };

protected:
  ptrinbuf buf;

public:
  ptristream(char* ptr, std::size_t len = 0) : std::istream(nullptr), buf(ptr, len) { rdbuf(&buf); }
};

} // namespace abacus
