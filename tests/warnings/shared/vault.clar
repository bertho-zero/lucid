(define-public (deposit (who principal)) (if (is-eq who tx-sender) (ok true) (err u1)))
