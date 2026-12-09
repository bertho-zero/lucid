;; clarity: 2
;; expect: lucid
;; lucid: stx.transfer(100, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)
;; lucid: stx.transfer_memo( 100, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5, 0x0102, )
;; lucid: stx.burn(1, tx.sender)
;; lucid: stx.balance_of(tx.sender) > 0
;; lucid: stx.account(tx.sender).locked
;; lucid: stx.liquid_supply > 0
(define-public (pay) (stx-transfer? u100 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))
(define-public (pay-memo) (stx-transfer-memo? u100 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5 0x0102))
(define-public (burn) (stx-burn? u1 tx-sender))
(define-read-only (balance) (> (stx-get-balance tx-sender) u0))
(define-read-only (account) (get locked (stx-account tx-sender)))
(define-read-only (supply) (> stx-liquid-supply u0))
