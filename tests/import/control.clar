;; clarity: 2
;; expect: lucid
;; lucid: return if 2u > 1u { "yes" } else { "no" };
;; lucid: else if n < 6
;; lucid: if 2u > 1u { count += 1; } return ok(count);
;; lucid: return err(1);
;; lucid: let b = a + 1;
;; lucid: count = 7;
;; lucid: count = 3;
;; lucid: require(2u > 1u, err(9));
;; lucid: let check = true;
(define-data-var count uint u0)
(define-read-only (branches) (if (> u2 u1) "yes" "no"))
(define-read-only (chain) (let ((n u5)) (if (< n u3) u1 (if (< n u6) u2 u3))))
(define-public (statements)
  (begin
    (if (> u2 u1) (var-set count (+ (var-get count) u1)) false)
    (ok (var-get count))))
(define-public (guard)
  (let ((n u5))
    (if (> n u3)
      (begin (var-set count u0) (err u1))
      (ok n))))
(define-read-only (nested) (let ((a u1)) (let ((b (+ a u1))) (* a b))))
(define-read-only (single) (begin (+ u1 u1)))
;; A sequence as the value of a binding, and inside `ok`: its statements first.
(define-public (bound) (let ((x (begin (var-set count u7) (var-get count)))) (ok x)))
(define-public (wrapped) (ok (begin (var-set count u3) (var-get count))))
(define-public (checked) (let ((check (asserts! (> u2 u1) (err u9)))) (ok check)))
