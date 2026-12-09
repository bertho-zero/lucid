;; clarity: 2
;; expect: lucid
;; lucid: to_consensus_buff(1u)
;; lucid: from_consensus_buff<uint>(0x
;; lucid: print({ event: "x", n: 1u })
(define-read-only (encoded) (to-consensus-buff? u1))
(define-read-only (decoded) (from-consensus-buff? uint 0x0100000000000000000000000000000001))
(define-public (printed) (ok (print { event: "x", n: u1 })))
