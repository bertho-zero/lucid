;; clarity: 2
;; expect: refused Clarity 7 refuses this Clarity, which Clarity 2 admitted: default value of `??`
(define-private (keep-none (x (buff 1)) (acc (optional (string-ascii 5)))) none)
(define-read-only (fetch) (default-to u1 (fold keep-none 0x (some "hello"))))
