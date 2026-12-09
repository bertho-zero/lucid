;; clarity: 2
;; expect: lucid
;; lucid: // A counter, with comments everywhere.
;; lucid: // The count.
;; lucid: state count: uint = 0; // starts at zero
;; lucid: //////////
;; lucid: // Adds one.
;; lucid: // read it first
;; lucid: // then write it
;; lucid: // the result
;; lucid: // a comment inside an expression
;; lucid: // at the end of the body
;; lucid: // ;;; three
;; lucid: // / not a doc comment
;; lucid: // at the end of the contract

;; A counter, with comments everywhere.

;; The count.
(define-data-var count uint u0) ;; starts at zero

;;;;;;;;;;
;; Adds one.
(define-public (increment)
  (let (
      ;; read it first
      (current (var-get count))
    )
    ;; then write it
    (var-set count (+ current
      ;; a comment inside an expression
      u1))
    ;; the result
    (ok (var-get count))
    ;; at the end of the body
  ))
;;;;; ;;; three
;;/ not a doc comment
(define-read-only (get-count) (var-get count))
;; at the end of the contract
