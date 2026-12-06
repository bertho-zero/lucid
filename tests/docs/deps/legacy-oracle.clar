;; A contract whose names have no Lucid spelling, that docs/naming.md calls.
(define-read-only (get-asset-price (asset-id uint))
  (ok (* asset-id u10)))

(define-read-only (getRawValue)
  { Raw_Field: u42 })
