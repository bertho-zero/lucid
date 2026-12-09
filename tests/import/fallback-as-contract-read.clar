;; clarity: 2
;; expect: clarity `as-contract` whose response is read
;; migration: `as-contract` (Clarity 1
;; lucid: (unwrap-panic (as-contract? ((with-all-assets-unsafe)) (match (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)
(define-public (fund) (stx-transfer? u1000 tx-sender (as-contract tx-sender)))
(define-public (pay) (ok (is-ok (as-contract (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)))))
(define-public (pay-fails) (ok (is-ok (as-contract (stx-transfer? u0 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)))))
