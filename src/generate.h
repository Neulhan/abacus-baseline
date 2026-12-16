/**
 * @addtogroup report
 */

/**
 * @file   generate.h
 *
 * @ingroup report
 */
#pragma once

#include "iterators.h"

#include <boost/random/mersenne_twister.hpp>
#include <boost/random/uniform_int.hpp>
#include <boost/random/uniform_real.hpp>
#include <boost/random/variate_generator.hpp>

namespace abacus {

class session_t;

class generate_posts_iterator
    : public iterator_facade_base<generate_posts_iterator, post_t*, boost::forward_traversal_tag> {
  session_t& session;
  unsigned int seed;
  std::size_t quantity;
  date_t next_date;
  date_t next_aux_date;

  mt19937 rnd_gen;

  using int_generator_t = variate_generator<mt19937&, uniform_int<>>;
  using real_generator_t = variate_generator<mt19937&, uniform_real<>>;

  uniform_int<> year_range;
  int_generator_t year_gen;
  uniform_int<> mon_range;
  int_generator_t mon_gen;
  uniform_int<> day_range;
  int_generator_t day_gen;

  uniform_int<> upchar_range;
  int_generator_t upchar_gen;
  uniform_int<> downchar_range;
  int_generator_t downchar_gen;
  uniform_int<> numchar_range;
  int_generator_t numchar_gen;

  uniform_int<> truth_range;
  int_generator_t truth_gen;
  uniform_int<> three_range;
  int_generator_t three_gen;
  uniform_int<> six_range;
  int_generator_t six_gen;
  uniform_int<> two_six_range;
  int_generator_t two_six_gen;

  uniform_int<> strlen_range;
  int_generator_t strlen_gen;

  uniform_real<> neg_number_range;
  real_generator_t neg_number_gen;
  uniform_real<> pos_number_range;
  real_generator_t pos_number_gen;

  xact_posts_iterator posts;

public:
  generate_posts_iterator(session_t& _session, unsigned int _seed = 0, std::size_t _quantity = 100);

  virtual ~generate_posts_iterator() noexcept { TRACE_DTOR(generate_posts_iterator); }

  virtual void increment();

protected:
  void generate_string(std::ostream& out, int len, bool only_alpha = false);
  bool generate_account(std::ostream& out, bool no_virtual = false, bool* out_is_virtual = nullptr);
  void generate_commodity(std::ostream& out, const string& exclude = "");
  string generate_amount(std::ostream& out, const value_t& not_this_amount = NULL_VALUE,
                         bool no_negative = false, const string& exclude = "");
  bool generate_post(std::ostream& out, bool no_amount = false, bool* out_is_virtual = nullptr);
  void generate_cost(std::ostream& out, const value_t& amount);
  void generate_date(std::ostream& out);
  void generate_state(std::ostream& out);
  void generate_code(std::ostream& out);
  void generate_payee(std::ostream& out);
  void generate_note(std::ostream& out);
  void generate_xact(std::ostream& out);
};

} // namespace abacus
