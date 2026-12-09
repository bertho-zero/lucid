;; clarity: 2
;; expect: clarity `let` in an expression
;; lucid: (define-read-only (inner) (+ u1 (let ((a u2)) (* a a))))
;; lucid: return inner() + 2u;
(define-read-only (inner) (+ u1 (let ((a u2)) (* a a))))
(define-read-only (outer) (+ (inner) u2))
