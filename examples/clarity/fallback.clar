(define-data-var hits uint u0)

(define-private (fallback)
  (begin
    (var-set hits (+ (var-get hits) u1))
    u9))

(define-public (pick (value (optional uint)))
  (ok (match value lucid-opt-0 lucid-opt-0 (fallback))))

(define-public (remember (value (response uint uint)))
  (let ((accepted (try! value)))
    (var-set hits (+ (var-get hits) u1))
    (ok accepted)))

(define-public (cancel)
  (begin
    (var-set hits (+ (var-get hits) u1))
    (err u900)))

(define-read-only (seen)
  (var-get hits))

