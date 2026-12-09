;; clarity: 6
;; expect: lucid
;; lucid: as contract with stx(10) {
;; lucid: as contract with all_assets_unsafe {
;; lucid: restrict assets of tx.sender with stx(5) {
;; lucid: as contract with ft(coin, 5), nft(badge, [1u]) { true }
;; lucid: as contract with staking(10), pox {
(define-fungible-token coin)
(define-non-fungible-token badge uint)
(define-public (fund) (stx-transfer? u1000 tx-sender current-contract))
(define-public (pay-out) (as-contract? ((with-stx u10)) (try! (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))))
(define-public (pay-too-much) (as-contract? ((with-stx u1)) (try! (stx-transfer? u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))))
(define-public (unsafe) (as-contract? ((with-all-assets-unsafe)) (try! (stx-transfer? u1 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))))
(define-public (restricted) (restrict-assets? tx-sender ((with-stx u5)) (try! (stx-transfer? u5 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))))
(define-public (tokens) (as-contract? ((with-ft current-contract "coin" u5) (with-nft current-contract "badge" (list u1))) true))
(define-public (staked) (as-contract? ((with-staking u10) (with-pox)) true))
