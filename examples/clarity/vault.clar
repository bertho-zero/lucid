(define-private (mul-div-down (a uint) (b uint) (c uint))
  (/ (* a b) c))

(define-private (div-up (a uint) (b uint))
  (let ((q (/ a b)))
    (if (is-eq (mod a b) u0)
      q
      (+ q u1))))

(define-private (mul-div-up (a uint) (b uint) (c uint))
  (div-up (* a b) c))

(define-private (min (a uint) (b uint))
  (if (< a b)
    a
    b))

(define-constant ERR_ZERO (err u1))

(define-fungible-token share)

(define-read-only (assets)
  (stx-get-balance current-contract))

(define-read-only (shares-for (amount uint))
  (let ((supply (ft-get-supply share)))
    (asserts! (not (is-eq supply u0)) amount)
    (mul-div-down amount supply (assets))))

(define-read-only (value-of (count uint))
  (let ((supply (ft-get-supply share)))
    (asserts! (not (is-eq supply u0)) u0)
    (mul-div-down count (assets) supply)))

(define-read-only (cost-of (count uint))
  (let ((supply (ft-get-supply share)))
    (asserts! (not (is-eq supply u0)) count)
    (mul-div-up count (assets) supply)))

(define-public (deposit (amount uint))
  (let ((count (shares-for amount)))
    (asserts! (> count u0) ERR_ZERO)
    (try! (stx-transfer? amount tx-sender current-contract))
    (try! (ft-mint? share count tx-sender))
    (ok count)))

(define-public (withdraw (count uint))
  (let ((owner tx-sender)
        (burned (min count (ft-get-balance share owner)))
        (paid (value-of burned)))
    (asserts! (> paid u0) ERR_ZERO)
    (try! (ft-burn? share burned owner))
    (try! (as-contract? ((with-stx paid)) (try! (stx-transfer? paid current-contract owner))))
    (ok paid)))

