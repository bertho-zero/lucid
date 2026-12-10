;; clarity: 2
;; expect: clarity `let` in an expression
;; lucid: (map-set owners u1 CONTRACT_OWNER)
;; lucid: const CONTRACT_OWNER = tx.sender;
(define-constant contract-owner tx-sender)
(define-map owners uint principal)
(define-public (set-owner) (begin (map-set owners u1 contract-owner) (ok (+ u1 (let ((a u1)) a)))))
(define-read-only (owner) (map-get? owners u1))
