;; clarity: 2
;; expect: clarity code run at deployment
;; lucid: (map-set owners u1 CONTRACT_OWNER)
;; lucid: const CONTRACT_OWNER = tx.sender;
(define-constant contract-owner tx-sender)
(define-map owners uint principal)
(map-set owners u1 contract-owner)
(define-read-only (owner) (map-get? owners u1))
