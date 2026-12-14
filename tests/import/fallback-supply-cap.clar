;; clarity: 2
;; expect: clarity the supply cap is an expression, and `Fungible<N>` takes a decimal number or a constant
;; lucid: (define-fungible-token velar (* u1000000000 DECIMALS))
;; lucid: velar.mint(5, tx.sender)
;; A supply cap that is neither a number nor a constant, as seven tokens of mainnet write it: the
;; definition stays in a `clarity` block, whose published text is the original's, and the Lucid
;; uses the token.
(define-constant DECIMALS u1000000)
(define-fungible-token velar (* u1000000000 DECIMALS))
(define-public (mint) (ft-mint? velar u5 tx-sender))
(define-read-only (supply) (ft-get-supply velar))
