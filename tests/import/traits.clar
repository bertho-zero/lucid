;; clarity: 2
;; expect: lucid
;; dep: import-trait
;; dep: import-target
;; lucid: import { reader as ReaderTrait } from .import-trait;
;; lucid: trait local_trait {
;; lucid: fn go(arg1: uint): Result<bool, uint>;
;; lucid: r: Trait<ReaderTrait>
;; lucid: r.read(1)
;; lucid: .import-target.read(5)
;; lucid: .import-target.peek(5)
;; lucid: contract.of(r)
(use-trait reader-trait .import-trait.reader)
(define-trait local-trait ((go (uint) (response bool uint))))
(define-private (call-reader (r <reader-trait>)) (contract-call? r read u1))
(define-public (called) (call-reader .import-target))
(define-public (called-literal) (contract-call? .import-target read u5))
(define-read-only (peeked) (contract-call? .import-target peek u5))
(define-private (owner-of (r <reader-trait>)) (contract-of r))
(define-read-only (whose) (owner-of .import-target))
