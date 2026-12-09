;; clarity: 2
;; expect: lucid
;; dep: import-trait
;; lucid: contract Implements implements .import-trait::reader {
(impl-trait .import-trait.reader)
(define-public (read (n uint)) (ok n))
