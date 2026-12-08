;; A stand-in for the sBTC withdrawal contract, for the snippets of the documentation and
;; tests/testnet.mjs: the one function they call, its name and its type, not the deployed code.
(define-read-only (get-burn-header (height uint))
  (get-burn-block-info? header-hash height))
