;; clarity: 2
;; expect: lucid
;; lucid: a + b + 1 + 2
;; lucid: clarity::`+`(1, 2, two())
;; lucid: 10 - 3 - 2
;; lucid: -5
;; lucid: 17 % 5
;; lucid: 2 ** 10
;; lucid: 17u.sqrt()
;; lucid: .log2()
;; lucid: clarity::is_eq(1, 1, 2)
;; lucid: true != false
;; lucid: .to_int()
;; lucid: .to_uint()
(define-private (two) u2)
(define-read-only (add) (let ((a u5) (b u7)) (+ a b u1 u2)))
;; The third operand is a call: the call of Clarity, which checks the sum after it.
(define-read-only (add-call) (+ u1 u2 (two)))
(define-read-only (sub) (- 10 3 2))
(define-read-only (negate) (- 5))
(define-read-only (mul) (* u3 u4))
(define-read-only (div) (/ 17 5))
(define-read-only (modulo) (mod 17 5))
(define-read-only (power) (pow u2 u10))
(define-read-only (root) (sqrti u17))
(define-read-only (logarithm) (log2 u1024))
(define-read-only (compare) (list (< 1 2) (<= u2 u2) (> 3 4) (>= u5 u4)))
(define-read-only (equal) (list (is-eq u1 u1) (is-eq 1 1 2) (not (is-eq true false)) (not true)))
(define-read-only (logic) (list (and true false) (or false true) (and true true false) (or false false true)))
(define-read-only (convert) { signed: (to-int u5), unsigned: (to-uint 7) })
