;; clarity: 2
;; expect: clarity `let` in an expression
;; migration: `as-contract` (Clarity 1
;; lucid: (unwrap-panic (unwrap-panic (as-contract? ((with-all-assets-unsafe)) (some (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)))))
;; An `as-contract` whose response is read, in a definition kept in Clarity for another reason:
;; the response carried out of `as-contract?` in an optional (step 18d).
(define-public (fund) (stx-transfer? u1000 tx-sender (as-contract tx-sender)))
(define-public (pay) (ok (+ u1 (let ((a u1)) (if (is-ok (as-contract (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))) a u0)))))
(define-public (pay-fails) (ok (+ u1 (let ((a u1)) (if (is-ok (as-contract (stx-transfer? u0 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))) a u0)))))
