import { lazy } from 'react';
import { Route } from '../../router';

// The routes of this area. Each screen is loaded when it is first opened.
const routes: Route[] = [
  { path: 'tail', screen: lazy(() => import('./Tail')), nav: 'Long tail', title: 'Long tail' },
];
export default routes;
