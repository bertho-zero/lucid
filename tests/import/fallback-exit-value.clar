;; clarity: 2
;; expect: clarity exit value that is not inert
(define-private (code) u7)
(define-public (unwrapped) (ok (unwrap! (some u1) (err (code)))))
