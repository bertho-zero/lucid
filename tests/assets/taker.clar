;; Called contract of the asset tests: it takes STX from tx-sender, or fails.
(define-public (take (n uint)) (stx-transfer? n tx-sender current-contract))
(define-public (fail) (if true (err u70) (ok true)))
;; A call that writes, then fails or not: its write is undone with its err.
(define-data-var calls uint u0)
(define-public (count (refuse bool)) (begin (var-set calls (+ (var-get calls) u1)) (if refuse (err u71) (ok (var-get calls)))))
(define-read-only (get-calls) (var-get calls))
