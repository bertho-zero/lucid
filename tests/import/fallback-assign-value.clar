;; clarity: 2
;; expect: clarity `var-set` used as a value
(define-data-var n uint u0)
(define-public (set-both) (ok (and (var-set n u1) (var-set n u2))))
(define-read-only (get-n) (var-get n))
