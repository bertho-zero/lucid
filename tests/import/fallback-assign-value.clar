;; clarity: 2
;; expect: lucid
;; lucid: n = 1; n = 2; return ok(true);
(define-data-var n uint u0)
(define-public (set-both) (ok (and (var-set n u1) (var-set n u2))))
(define-read-only (get-n) (var-get n))
