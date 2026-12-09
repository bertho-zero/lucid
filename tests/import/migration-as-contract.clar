;; clarity: 2
;; expect: lucid
;; migration: `(as-contract tx-sender)` written `contract.self`
;; migration: `as-contract` (Clarity 1
;; lucid: // lucidc import: was `as-contract` (Clarity 1
;; lucid: stx.transfer(1000, tx.sender, contract.self)
;; lucid: as contract with all_assets_unsafe { stx.transfer(10, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)? }!;
;; lucid: as contract with all_assets_unsafe { stx.transfer(10, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5) ?? return err(7) }!
;; lucid: as contract with all_assets_unsafe { stx.transfer(10, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)! }!
;; lucid: return as contract with all_assets_unsafe { stx.transfer(10, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)? };
;; lucid: as contract with all_assets_unsafe { 1u + 2u }!
(define-public (fund) (stx-transfer? u1000 tx-sender (as-contract tx-sender)))
(define-public (pay) (begin (try! (as-contract (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))) (ok true)))
(define-public (pay-unwrap) (ok (unwrap! (as-contract (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)) (err u7))))
(define-public (pay-panic) (ok (unwrap-panic (as-contract (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)))))
(define-public (pay-tail) (as-contract (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)))
(define-read-only (me) (as-contract tx-sender))
(define-read-only (plain) (as-contract (+ u1 u2)))
