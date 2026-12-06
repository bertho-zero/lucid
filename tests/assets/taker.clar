;; Called contract of the asset tests: it takes STX from tx-sender, or fails.
(define-public (take (n uint)) (stx-transfer? n tx-sender current-contract))
(define-public (fail) (if true (err u70) (ok true)))
