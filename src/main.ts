import { mount } from 'svelte'
import './app.css'
import App from './App.svelte'
import { wearRemembered } from './lib/appearance.svelte.ts'

wearRemembered()

export default mount(App, { target: document.getElementById('app')! })
