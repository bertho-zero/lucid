;; clarity: 2
;; expect: lucid
;; lucid: let value = some(1u); let exit_value = err(total + 1u); return ok(value ?? return exit_value);
;; lucid: let exit_value = err(logged(9)); value ?? return exit_value; return ok(true);
;; lucid: let a = value ?? return exit_value;
;; lucid: let value = attempt(); let exit_value = code(); return value.err() ?? return exit_value;
(define-data-var total uint u340282366920938463463374607431768211455)
(define-private (logged (n uint)) (begin (print n) n))
(define-read-only (code) u7)
(define-read-only (attempt) (if true (err u3) (ok u1)))
;; The exit value overflows: Clarity evaluates it even for `some`, and aborts.
(define-read-only (overflows) (ok (unwrap! (some u1) (err (+ (var-get total) u1)))))
;; The exit value prints, even for `some`.
(define-public (prints)
  (begin
    (unwrap! (some u1) (err (logged u9)))
    (ok true)))
;; The value of a binding.
(define-read-only (bound) (let ((a (unwrap! (some u2) (err (code))))) (ok a)))
;; The value of the function, and `unwrap-err!`.
(define-read-only (tail) (unwrap! (attempt) (code)))
(define-read-only (failed) (unwrap-err! (attempt) (code)))
