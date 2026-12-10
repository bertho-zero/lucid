;; clarity: 2
;; expect: clarity exit value that is not inert
(define-private (code) u7)
(define-public (unwrapped) (ok (+ u1 (unwrap! (some u1) (err (code))))))
