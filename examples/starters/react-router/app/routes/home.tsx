import { Link } from 'react-router';

export function meta() {
  return [{ title: 'Inkoxide on React Router' }];
}

export default function Home() {
  return (
    <main>
      <h1>Inkoxide on React Router</h1>
      <p>
        <Link to="/invoice" reloadDocument>
          /invoice
        </Link>{' '}
        is an invoice rendered by a resource route.
      </p>
    </main>
  );
}
