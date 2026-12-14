;; clarity: 2
;; expect: lucid
;; lucid: token coin: Fungible<1000000>;
;; lucid: token points: Fungible;
;; lucid: token badge: NonFungible<uint>;
;; lucid: token capped: Fungible<MAX_SUPPLY>;
;; lucid: coin.mint(100, tx.sender)?;
;; lucid: badge.mint(1, tx.sender)
;; lucid: coin.transfer(10, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)?;
;; lucid: badge.transfer(1, tx.sender, 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)
;; lucid: coin.burn(5, tx.sender)
;; lucid: badge.burn(9, tx.sender)
;; lucid: coin.balance_of(tx.sender)
;; lucid: coin.total_supply()
;; lucid: badge.owner_of(1)
(define-fungible-token coin u1000000)
(define-fungible-token points)
(define-non-fungible-token badge uint)
(define-constant max-supply u500)
(define-fungible-token capped max-supply)
(define-public (mint)
  (begin
    (try! (ft-mint? coin u100 tx-sender))
    (try! (ft-mint? points u5 tx-sender))
    (nft-mint? badge u1 tx-sender)))
(define-public (move)
  (begin
    (try! (ft-transfer? coin u10 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))
    (nft-transfer? badge u1 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)))
(define-public (burn) (ft-burn? coin u5 tx-sender))
(define-public (burn-badge) (nft-burn? badge u9 tx-sender))
(define-read-only (balances) { coin: (ft-get-balance coin tx-sender), supply: (ft-get-supply coin), owner: (nft-get-owner? badge u1) })
