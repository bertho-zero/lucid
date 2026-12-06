;; Clarity dependency written by hand: its actual names are used to resolve the Lucid names.
(impl-trait .naming-vault.price-source)

(define-read-only (get-asset-price (asset-id uint))
  (if (> asset-id u0)
    (ok { unit-price: (* asset-id u10), last-update: u7 })
    (err u1)))

(define-public (get-price (asset-id uint))
  (ok (* asset-id u10)))

(define-read-only (getRawValue)
  { Raw_Field: u42 })
