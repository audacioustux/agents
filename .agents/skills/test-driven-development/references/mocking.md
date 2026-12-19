# When to Mock

Keep the code responsible for the guarantee real. Replace a dependency at a boundary when running it would be unsafe, slow or nondeterministic, or when a failure is otherwise hard to trigger. A clock can control expiry; a fake store can exercise the caller's error handling but cannot prove database rollback.

Prefer observing results to counting calls between internal collaborators. If the outgoing action **is** the promise, inspect what crossed the boundary, including destination, arguments, order or count where they matter. A recorder accepting any request and returning success would miss a send to the wrong recipient.

For realistic responses and failure paths, see [Anti-Pattern 4](testing-anti-patterns.md#anti-pattern-4-mock-drift).

## Designing for Mockability

At system boundaries, design interfaces that are easy to mock:

**1. Use dependency injection**

Pass external dependencies in rather than creating them internally:

```typescript
// Easy to mock
function processPayment(order, paymentClient) {
  return paymentClient.charge(order.total);
}

// Hard to mock
function processPayment(order) {
  const client = new StripeClient(process.env.STRIPE_KEY);
  return client.charge(order.total);
}
```

**2. Prefer SDK-style interfaces over generic fetchers**

Create specific functions for each external operation instead of one generic function with conditional logic:

```typescript
// GOOD: Each function is independently mockable
const api = {
  getUser: (id) => fetch(`/users/${id}`),
  getOrders: (userId) => fetch(`/users/${userId}/orders`),
  createOrder: (data) => fetch('/orders', { method: 'POST', body: data }),
};

// BAD: Mocking requires conditional logic inside the mock
const api = {
  fetch: (endpoint, options) => fetch(endpoint, options),
};
```

The SDK approach means:
- Each mock returns one specific shape
- No conditional logic in test setup
- Easier to see which endpoints a test exercises
- Type safety per endpoint
