;; clarity: 2
;; expect: clarity `var-set` used as a value
;; lucid: (define-public (set-then-test) (ok (and (var-set n u1) (> (var-get n) u0))))
;; lucid: (define-public (test-or-set) (ok (or (> (var-get n) u5) (var-set n u6))))
(define-data-var n uint u0)
;; A statement in an operand of `and` other than the last, and in an operand of `or`.
(define-public (set-then-test) (ok (and (var-set n u1) (> (var-get n) u0))))
(define-public (test-or-set) (ok (or (> (var-get n) u5) (var-set n u6))))
(define-read-only (get-n) (var-get n))
