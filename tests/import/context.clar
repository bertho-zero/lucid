;; clarity: 3
;; expect: lucid
;; lucid: sender: tx.sender
;; lucid: caller: contract.caller
;; lucid: sponsor: tx.sponsor
;; lucid: id: chain.id
;; lucid: mainnet: chain.is_mainnet
;; lucid: regtest: chain.is_regtest
;; lucid: block.height > 0
;; lucid: block.burn_height > 0
;; lucid: block.tenure_height > 0
;; lucid: block.info(1).id_header_hash
;; lucid: block.tenure_info(1).burnchain_header_hash
;; lucid: block.burn_info(1).header_hash
(define-read-only (who) { sender: tx-sender, caller: contract-caller, sponsor: tx-sponsor? })
(define-read-only (chain) { id: chain-id, mainnet: is-in-mainnet, regtest: is-in-regtest })
(define-read-only (heights) (list (> stacks-block-height u0) (> burn-block-height u0) (> tenure-height u0)))
(define-read-only (blocks)
  (list
    (is-some (get-stacks-block-info? id-header-hash u1))
    (is-some (get-tenure-info? burnchain-header-hash u1))
    (is-some (get-burn-block-info? header-hash u1))))
