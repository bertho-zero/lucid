;; clarity: 4
;; expect: lucid
;; lucid: block.time > 0
;; lucid: return contract.self;
;; lucid: contract.hash('ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5).is_err()
(define-read-only (time) (> stacks-block-time u0))
(define-read-only (self) current-contract)
(define-read-only (hash) (is-err (contract-hash? 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)))
