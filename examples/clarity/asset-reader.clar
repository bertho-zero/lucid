(use-trait Fungible 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait)

(use-trait Collectible 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait.nft-trait)

(define-public (inspect (ft <Fungible>) (nft <Collectible>) (who principal) (id uint))
  (match (contract-call? ft get-balance who)
    amount
    (let ((owner (try! (contract-call? nft get-owner id))))
      (ok { balance: amount, owner: owner }))
    reason
    (err reason)))

