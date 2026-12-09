;; Clarity dependency of the naming tests (naming/invalid, naming/valid): a trait whose name
;; holds a word with digits, functions and fields in kebab-case, names in mixed case
;; (getRawValue, the trait dispatcherTrait), the field Raw_Field, which no spelling gives, and the
;; fields L and MASK in capitals. It is also declared under the names BNS-V2 and zvstBTC.
(define-trait sip-010-trait ((get-balance (principal) (response uint uint))))
(define-trait dispatcherTrait ((dispatchCall (uint) (response bool uint))))
(define-read-only (get-price (id uint)) (ok id))
(define-read-only (get-quote (id uint)) { unit-price: id, last-update: u7 })
(define-read-only (getRawValue) { Raw_Field: u42 })
(define-read-only (get-flags) { L: u1, MASK: u6, low: u2 })
