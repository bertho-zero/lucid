;; clarity: 2
;; expect: lucid
;; dep: import-counter
;; migration: `as-contract` (Clarity 1
;; lucid: let _ = as contract with all_assets_unsafe { stx.transfer(10, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5) }!;
;; lucid: match as contract with all_assets_unsafe { stx.transfer(10, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5) }! {
;; lucid: return ok( as contract with all_assets_unsafe { stx.transfer(10, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5) }!.is_ok(), );
;; lucid: let r = as contract with all_assets_unsafe { stx.transfer(0, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5) }!;
;; lucid: return to_bool( as contract with all_assets_unsafe { stx.transfer(10, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5) }!, );
;; lucid: require( as contract with all_assets_unsafe { stx.transfer(0, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5) }!.is_ok(), err(5), );
;; lucid: if as contract with all_assets_unsafe { stx.transfer(10, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5) }!.is_ok() {
;; An `as-contract` (Clarity 1-3) whose response is read (step 18d), in each context where
;; mainnet reads it: the code run at deployment, the subject of `match`, `is-ok`, a `let`, the
;; argument of a function, `asserts!`, `if`. Written `as contract with all_assets_unsafe { ... }!`,
;; the body's response, which nothing exceeds (Clarity 2).
(define-data-var paid bool false)
;; Funded at deployment, then paying from the contract: a transfer, and one that fails.
(stx-transfer? u1000 tx-sender (as-contract tx-sender))
(as-contract (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))
(as-contract (stx-transfer? u0 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))
(define-private (to-bool (r (response bool uint))) (match r v (ok v) failed (ok false)))
(define-public (pay-match) (match (as-contract (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)) v (ok v) failed (err (+ failed u10))))
(define-public (pay-match-fails) (match (as-contract (stx-transfer? u0 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)) v (ok v) failed (err (+ failed u10))))
(define-public (pay-is-ok) (ok (is-ok (as-contract (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)))))
(define-public (pay-let) (let ((r (begin (var-set paid true) (as-contract (stx-transfer? u0 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))))) (ok (is-err r))))
(define-public (pay-argument) (to-bool (as-contract (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))))
(define-public (pay-asserts) (begin (asserts! (is-ok (as-contract (stx-transfer? u0 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))) (err u5)) (ok true)))
(define-public (pay-if) (if (is-ok (as-contract (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))) (ok u1) (ok u2)))
(define-public (call-fails) (match (as-contract (contract-call? .import-counter fail)) v (ok v) failed (err (+ failed u1))))
(define-public (call) (match (as-contract (contract-call? .import-counter bump)) v (ok v) failed (err (+ failed u1))))
(define-read-only (balance) (stx-get-balance (as-contract tx-sender)))
(define-read-only (was-paid) (var-get paid))
